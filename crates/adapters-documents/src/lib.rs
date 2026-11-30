//! Document adapters (ADR 0009): the text layer of a PDF, read in-process
//! with `lopdf` (pure Rust). No network, no native library, no text
//! recognition: a scan yields no text and the use case says so.

#![forbid(unsafe_code)]

use lopdf::{Document, Error as PdfError, LoadOptions};
use pai_application::ports::{DocumentError, PdfTextReader};

/// Bound on what any one stream may inflate to, so a small "decompression
/// bomb" cannot exhaust memory. Ordinary text pages are far below it.
const MAX_DECOMPRESSED_BYTES: usize = 64 * 1024 * 1024;

/// Reads PDF text with `lopdf`.
#[derive(Debug, Default, Clone, Copy)]
pub struct LopdfTextReader;

impl PdfTextReader for LopdfTextReader {
    fn pdf_text(&self, bytes: &[u8]) -> Result<String, DocumentError> {
        if !bytes.starts_with(b"%PDF") {
            return Err(DocumentError::Unreadable);
        }
        let options = LoadOptions {
            max_decompressed_size: Some(MAX_DECOMPRESSED_BYTES),
            ..LoadOptions::default()
        };
        // An empty user password is tried automatically (common for PDFs
        // that only restrict printing or copying).
        let doc = Document::load_mem_with_options(bytes, options).map_err(|e| match e {
            PdfError::InvalidPassword | PdfError::Decryption(_) | PdfError::UnsupportedSecurityHandler(_) => {
                DocumentError::Encrypted
            }
            _ => DocumentError::Unreadable,
        })?;
        if doc.trailer.has(b"Encrypt") && !doc.was_encrypted() {
            return Err(DocumentError::Encrypted);
        }

        let pages: Vec<u32> = doc.get_pages().keys().copied().collect();
        if pages.is_empty() {
            return Err(DocumentError::Unreadable);
        }
        let mut out = Vec::with_capacity(pages.len());
        let mut readable = 0;
        for page in pages {
            // A page lopdf cannot decode (an exotic font encoding) is skipped;
            // the owner sees what was read in the preview.
            let chunks = doc.extract_text_chunks_with_limit(&[page], MAX_DECOMPRESSED_BYTES);
            let mut text = String::new();
            let mut any_ok = chunks.is_empty();
            for chunk in chunks.into_iter().flatten() {
                any_ok = true;
                text.push_str(&chunk);
            }
            if any_ok {
                readable += 1;
            }
            out.push(text.trim().to_owned());
        }
        if readable == 0 {
            return Err(DocumentError::Unreadable);
        }
        Ok(out.join("\n\n"))
    }
}

#[cfg(test)]
mod tests {
    use lopdf::content::{Content, Operation};
    use lopdf::{EncryptionState, EncryptionVersion, Object, Permissions, Stream, dictionary};

    use super::*;

    /// A PDF whose pages show these lines in Helvetica (empty = no text, like a scan).
    fn pdf(pages: &[&[&str]]) -> Document {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
            "Encoding" => "WinAnsiEncoding",
        });
        let resources_id = doc.add_object(dictionary! { "Font" => dictionary! { "F1" => font_id } });
        let mut kids = Vec::new();
        for lines in pages {
            let mut ops = vec![
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["F1".into(), 12.into()]),
                Operation::new("Td", vec![72.into(), 720.into()]),
                Operation::new("TL", vec![14.into()]),
            ];
            for line in *lines {
                ops.push(Operation::new("Tj", vec![Object::string_literal(*line)]));
                ops.push(Operation::new("T*", vec![]));
            }
            ops.push(Operation::new("ET", vec![]));
            let content = Content { operations: ops };
            let content_id = doc.add_object(Stream::new(dictionary! {}, content.encode().unwrap()));
            kids.push(
                doc.add_object(dictionary! {
                    "Type" => "Page",
                    "Parent" => pages_id,
                    "Contents" => content_id,
                })
                .into(),
            );
        }
        let count = i64::try_from(kids.len()).unwrap();
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => kids,
                "Count" => count,
                "Resources" => resources_id,
                "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            }),
        );
        let catalog_id = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        doc.trailer.set("Root", catalog_id);
        let id = Object::string_literal(b"0123456789abcdef".to_vec());
        doc.trailer.set("ID", vec![id.clone(), id]);
        doc
    }

    fn bytes(mut doc: Document) -> Vec<u8> {
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    #[test]
    fn reads_the_text_of_every_page() {
        let doc = pdf(&[&["Bonjour Paul,", "Merci pour hier."], &["A demain."]]);
        let text = LopdfTextReader.pdf_text(&bytes(doc)).unwrap();
        assert!(text.contains("Bonjour Paul,"), "{text:?}");
        assert!(text.contains("Merci pour hier."), "{text:?}");
        let (first, second) = text
            .split_once("\n\n")
            .expect("pages are separated by a blank line");
        assert!(
            first.contains("Merci") && second.contains("A demain."),
            "{text:?}"
        );
    }

    #[test]
    fn a_page_without_text_yields_no_text() {
        let text = LopdfTextReader.pdf_text(&bytes(pdf(&[&[]]))).unwrap();
        assert!(text.trim().is_empty(), "{text:?}");
    }

    #[test]
    fn non_pdf_and_damaged_files_are_unreadable() {
        assert_eq!(LopdfTextReader.pdf_text(b"hello"), Err(DocumentError::Unreadable));
        assert_eq!(
            LopdfTextReader.pdf_text(b"%PDF-1.7\n garbage with no objects"),
            Err(DocumentError::Unreadable)
        );
    }

    #[test]
    fn a_password_protected_pdf_is_reported_as_such() {
        let mut doc = pdf(&[&["Secret"]]);
        let state = EncryptionState::try_from(EncryptionVersion::V2 {
            document: &doc,
            owner_password: "owner",
            user_password: "user",
            key_length: 128,
            permissions: Permissions::all(),
        })
        .unwrap();
        doc.encrypt(&state).unwrap();
        assert_eq!(
            LopdfTextReader.pdf_text(&bytes(doc)),
            Err(DocumentError::Encrypted)
        );
    }

    #[test]
    fn an_empty_user_password_is_opened() {
        let mut doc = pdf(&[&["Lisible"]]);
        let state = EncryptionState::try_from(EncryptionVersion::V2 {
            document: &doc,
            owner_password: "owner",
            user_password: "",
            key_length: 128,
            permissions: Permissions::PRINTABLE,
        })
        .unwrap();
        doc.encrypt(&state).unwrap();
        let text = LopdfTextReader.pdf_text(&bytes(doc)).unwrap();
        assert!(text.contains("Lisible"), "{text:?}");
    }
}
