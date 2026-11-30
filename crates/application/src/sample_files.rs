//! Reading a dropped or picked file as writing-sample text (ADR 0009).
//!
//! [`ReadSampleFile`] turns the bytes of a `.txt`, `.md` or `.pdf` file into
//! text the owner previews, edits and splits before anything is saved. It
//! stores nothing and audits nothing: the import ([`crate::style`]) does.
//! The file name is only used for its extension; it is never logged.

use pai_domain::DomainError;
use pai_domain::style::{MAX_FILE_BYTES, SampleProblem, is_supported_file};

use crate::AppError;
use crate::ports::{DocumentError, PdfTextReader};

pub struct ReadSampleFile<'a> {
    pdf: &'a dyn PdfTextReader,
}

impl<'a> ReadSampleFile<'a> {
    pub fn new(pdf: &'a dyn PdfTextReader) -> Self {
        Self { pdf }
    }

    /// The text of one file, ready for the preview.
    ///
    /// - Text and Markdown must be UTF-8; they are kept as written (a byte
    ///   order mark is dropped).
    /// - PDF text is tidied: line endings, trailing spaces, control
    ///   characters and runs of blank lines.
    /// - A PDF whose text has no letter or digit is a scan or images of text.
    pub fn execute(&self, name: &str, bytes: &[u8]) -> Result<String, AppError> {
        if bytes.len() > MAX_FILE_BYTES {
            return Err(problem(SampleProblem::TooLarge));
        }
        if !is_supported_file(name) {
            return Err(problem(SampleProblem::UnsupportedFileType));
        }
        if bytes.is_empty() {
            return Err(problem(SampleProblem::Empty));
        }
        let text = if is_pdf(name) {
            let raw = self.pdf.pdf_text(bytes).map_err(|e| {
                problem(match e {
                    DocumentError::Unreadable => SampleProblem::UnreadablePdf,
                    DocumentError::Encrypted => SampleProblem::EncryptedPdf,
                })
            })?;
            let text = tidy_pdf_text(&raw);
            if !text.chars().any(char::is_alphanumeric) {
                return Err(problem(SampleProblem::NoTextInPdf));
            }
            text
        } else {
            let text = std::str::from_utf8(bytes).map_err(|_| problem(SampleProblem::NotText))?;
            if text.contains('\0') {
                return Err(problem(SampleProblem::NotText));
            }
            text.strip_prefix('\u{feff}').unwrap_or(text).to_owned()
        };
        if text.trim().is_empty() {
            return Err(problem(SampleProblem::Empty));
        }
        Ok(text)
    }
}

fn problem(p: SampleProblem) -> AppError {
    DomainError::InvalidSample(p).into()
}

fn is_pdf(name: &str) -> bool {
    name.rsplit('.')
        .next()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
}

/// Unix line endings, no control characters but tabs and newlines, no
/// trailing spaces, at most one blank line in a row, trimmed.
pub fn tidy_pdf_text(raw: &str) -> String {
    let normalized = raw.replace("\r\n", "\n").replace(['\r', '\u{c}'], "\n");
    let mut out = String::with_capacity(normalized.len());
    let mut blank_run = 0;
    for line in normalized.lines() {
        let line: String = line.chars().filter(|c| *c == '\t' || !c.is_control()).collect();
        let line = line.trim_end();
        if line.trim().is_empty() {
            blank_run += 1;
            if blank_run > 1 {
                continue;
            }
            out.push('\n');
        } else {
            blank_run = 0;
            out.push_str(line);
            out.push('\n');
        }
    }
    out.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::FakePdfReader;

    fn read(reader: &FakePdfReader, name: &str, bytes: &[u8]) -> Result<String, AppError> {
        ReadSampleFile::new(reader).execute(name, bytes)
    }

    fn invalid(p: SampleProblem) -> Result<String, AppError> {
        Err(AppError::InvalidInput(DomainError::InvalidSample(p)))
    }

    #[test]
    fn text_and_markdown_are_kept_as_written() {
        let r = FakePdfReader::text("unused");
        assert_eq!(
            read(&r, "posts/launch.md", "# Titre\n\nOn a livré.  \n".as_bytes()).unwrap(),
            "# Titre\n\nOn a livré.  \n"
        );
        assert_eq!(
            read(&r, "a.TXT", "\u{feff}Salut".as_bytes()).unwrap(),
            "Salut",
            "a byte order mark is not part of the text"
        );
        assert_eq!(r.calls(), 0, "text files never reach the PDF reader");
    }

    #[test]
    fn pdf_text_is_read_through_the_port_and_tidied() {
        let r = FakePdfReader::text("Bonjour à tous,\r\n\r\n\r\n\r\nVoici la suite.   \u{c}Page 2\u{0}\n");
        assert_eq!(
            read(&r, "lettre.pdf", b"%PDF-1.7 ...").unwrap(),
            "Bonjour à tous,\n\nVoici la suite.\nPage 2"
        );
        assert_eq!(r.calls(), 1);
    }

    #[test]
    fn a_scanned_pdf_is_reported_as_having_no_text() {
        // Image-only pages often yield nothing but whitespace or stray marks.
        let r = FakePdfReader::text("  \n\n · \n");
        assert_eq!(read(&r, "scan.pdf", b"%PDF"), invalid(SampleProblem::NoTextInPdf));
    }

    #[test]
    fn unreadable_and_protected_pdfs_say_why() {
        let broken = FakePdfReader::failing(DocumentError::Unreadable);
        assert_eq!(
            read(&broken, "x.pdf", b"nope"),
            invalid(SampleProblem::UnreadablePdf)
        );
        let locked = FakePdfReader::failing(DocumentError::Encrypted);
        assert_eq!(
            read(&locked, "x.pdf", b"%PDF"),
            invalid(SampleProblem::EncryptedPdf)
        );
    }

    #[test]
    fn empty_large_binary_and_unsupported_files_are_refused() {
        let r = FakePdfReader::text("Du texte");
        assert_eq!(read(&r, "a.md", b""), invalid(SampleProblem::Empty));
        assert_eq!(read(&r, "a.md", b" \n\t "), invalid(SampleProblem::Empty));
        assert_eq!(read(&r, "a.pdf", b""), invalid(SampleProblem::Empty));
        assert_eq!(
            read(&r, "photo.jpg", b"\xff\xd8"),
            invalid(SampleProblem::UnsupportedFileType)
        );
        assert_eq!(
            read(&r, "a.docx", b"PK"),
            invalid(SampleProblem::UnsupportedFileType)
        );
        assert_eq!(
            read(&r, "a.txt", b"\xff\xfe\x00a"),
            invalid(SampleProblem::NotText)
        );
        assert_eq!(read(&r, "a.txt", b"a\0b"), invalid(SampleProblem::NotText));
        let big = vec![b'a'; MAX_FILE_BYTES + 1];
        assert_eq!(read(&r, "big.pdf", &big), invalid(SampleProblem::TooLarge));
        assert_eq!(read(&r, "big.txt", &big), invalid(SampleProblem::TooLarge));
        assert_eq!(r.calls(), 0, "refused files are never parsed");
        assert!(read(&r, "ok.txt", &vec![b'a'; MAX_FILE_BYTES]).is_ok());
    }

    #[test]
    fn tidy_keeps_paragraphs_and_tabs() {
        assert_eq!(tidy_pdf_text("\n\na\tb  \n\n\n\nc\n\n"), "a\tb\n\nc");
    }
}
