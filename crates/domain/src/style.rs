//! Style Studio writing samples (ADR 0006, PRODUCT_SPEC.md §2.2, §3.3, Story A).
//!
//! A sample is a library [`Source`] with one segment holding the exact text,
//! plus a [`WritingSample`] record for what only samples need: title,
//! provenance, authorship and a context label. Only samples the owner says
//! they wrote are style-eligible (architecture invariant 3).

use std::fmt;
use std::str::FromStr;

use crate::DomainError;
use crate::ids::{SegmentId, SourceId, WritingProfileId, WritingSampleId};
use crate::privacy::{Authorship, PrivacyScope};
use crate::source::{ContentHash, ProcessingStatus, Source, SourceKind, SourceSegment};
use crate::time::Timestamp;

/// Longest sample accepted (a long essay or a large export of short posts).
pub const MAX_SAMPLE_CHARS: usize = 200_000;
/// Longest title kept; longer ones are cut with an ellipsis.
pub const MAX_TITLE_CHARS: usize = 120;
/// Longest file path kept as provenance.
pub const MAX_PATH_CHARS: usize = 1_024;
/// Length of the list preview.
pub const PREVIEW_CHARS: usize = 280;
/// File types imported: plain text and Markdown, kept as written, and PDF,
/// whose text is extracted on this Mac (ADR 0009).
pub const SUPPORTED_EXTENSIONS: [&str; 4] = ["txt", "md", "markdown", "pdf"];
/// Largest file read for samples (ADR 0009). Bigger files are refused before
/// they are read, so one file cannot exhaust memory.
pub const MAX_FILE_BYTES: usize = 20 * 1024 * 1024;

/// Why a sample could not be imported. Shown to the owner; never holds content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleProblem {
    Empty,
    TooLong,
    /// Binary data, or bytes that are not UTF-8 text.
    NotText,
    UnsupportedFileType,
    InvalidPath,
    /// More files than one import call accepts.
    TooManyFiles,
    /// The file is larger than [`MAX_FILE_BYTES`].
    TooLarge,
    /// A PDF with no text layer: a scan or images of text.
    NoTextInPdf,
    /// The file is not a PDF, or a damaged one.
    UnreadablePdf,
    /// A PDF that needs a password to open.
    EncryptedPdf,
}

impl fmt::Display for SampleProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Empty => "it is empty",
            Self::TooLong => "it is longer than 200,000 characters",
            Self::NotText => "it is not plain text",
            Self::UnsupportedFileType => "only .txt, .md and .pdf files can be imported",
            Self::InvalidPath => "its file name is not valid",
            Self::TooManyFiles => "too many files in one import",
            Self::TooLarge => "it is larger than 20 MB",
            Self::NoTextInPdf => {
                "it has no text to copy: probably a scan or images of text (no text recognition here)"
            }
            Self::UnreadablePdf => "it could not be read as a PDF",
            Self::EncryptedPdf => "it is protected by a password",
        })
    }
}

/// The context a sample comes from (PRODUCT_SPEC.md §2.2). A label describes
/// where the writing comes from; it is not a style profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StyleLabel {
    TextMessages,
    Conversations,
    Essays,
    Professional,
    Social,
    Other,
}

impl StyleLabel {
    pub const ALL: [Self; 6] = [
        Self::TextMessages,
        Self::Conversations,
        Self::Essays,
        Self::Professional,
        Self::Social,
        Self::Other,
    ];

    /// Stable storage/IPC code. Never change these strings.
    pub const fn code(self) -> &'static str {
        match self {
            Self::TextMessages => "text_messages",
            Self::Conversations => "conversations",
            Self::Essays => "essays",
            Self::Professional => "professional",
            Self::Social => "social",
            Self::Other => "other",
        }
    }
}

impl FromStr for StyleLabel {
    type Err = DomainError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|l| l.code() == s)
            .ok_or_else(|| DomainError::UnknownValue {
                kind: "style label",
                value: s.to_owned(),
            })
    }
}

/// Where a sample came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SampleOrigin {
    /// Pasted into the app.
    Pasted,
    /// A file the owner picked, by its path relative to the chosen folder
    /// (or just its name).
    File { path: String },
    /// A post from the owner's LinkedIn data export, with its link if known.
    LinkedInPost { link: Option<String> },
    /// A comment the owner wrote on LinkedIn, from the data export.
    LinkedInComment { link: Option<String> },
    /// Bundled public-domain writing of a demo person (ADR 0012), with the
    /// public page it was taken from. Only the app's seeder creates it.
    Demo { source: String },
}

impl SampleOrigin {
    pub const fn kind_code(&self) -> &'static str {
        match self {
            Self::Pasted => "pasted",
            Self::File { .. } => "file",
            Self::LinkedInPost { .. } => "linkedin_post",
            Self::LinkedInComment { .. } => "linkedin_comment",
            Self::Demo { .. } => "demo",
        }
    }

    pub fn path(&self) -> Option<&str> {
        match self {
            Self::Pasted => None,
            Self::File { path } => Some(path),
            Self::LinkedInPost { link } | Self::LinkedInComment { link } => link.as_deref(),
            Self::Demo { source } => Some(source),
        }
    }

    /// Rebuild from stored parts.
    pub fn from_parts(kind: &str, path: Option<String>) -> Result<Self, DomainError> {
        match (kind, path) {
            ("pasted", None) => Ok(Self::Pasted),
            ("file", Some(path)) => Ok(Self::File { path }),
            ("linkedin_post", link) => Ok(Self::LinkedInPost { link }),
            ("linkedin_comment", link) => Ok(Self::LinkedInComment { link }),
            ("demo", Some(source)) => Ok(Self::Demo { source }),
            (other, _) => Err(DomainError::UnknownValue {
                kind: "sample origin",
                value: other.to_owned(),
            }),
        }
    }
}

/// `true` for file names this slice imports (`.txt`, `.md`, `.markdown`).
pub fn is_supported_file(path: &str) -> bool {
    file_name(path).rsplit_once('.').is_some_and(|(stem, ext)| {
        !stem.is_empty() && SUPPORTED_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str())
    })
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WritingSample {
    pub id: WritingSampleId,
    /// The voice it teaches ("Me", "Work"…).
    pub profile: WritingProfileId,
    pub source_id: SourceId,
    pub segment_id: SegmentId,
    pub title: String,
    pub origin: SampleOrigin,
    /// When it was written, if known (a file's modification time).
    pub written_at: Option<Timestamp>,
    pub imported_at: Timestamp,
    pub content_hash: ContentHash,
    /// The owner's statement of who wrote it.
    pub authorship: Authorship,
    pub label: Option<StyleLabel>,
    /// Who may use it (stored once, on the source).
    pub scope: PrivacyScope,
}

impl WritingSample {
    /// Only text the owner says they wrote may be used as their style
    /// (architecture invariant 3, privacy rule 5). The one exception is a
    /// bundled demo sample: it teaches its demo person's style, inside that
    /// person's read-only demo profile only (ADR 0012).
    pub fn is_style_eligible(&self) -> bool {
        self.authorship == Authorship::User || self.is_demo()
    }

    /// Bundled demo writing (ADR 0012): read-only.
    pub fn is_demo(&self) -> bool {
        matches!(self.origin, SampleOrigin::Demo { .. })
    }
}

/// Longest profile name (characters).
pub const MAX_PROFILE_NAME_CHARS: usize = 60;

/// A named voice of the owner. Each has its own samples per context, so
/// "Me" and "Work" can sound different. Only text the owner wrote counts,
/// whatever the profile (a profile is not a way to imitate someone else).
///
/// The exception is a **demo profile** (ADR 0012): a bundled, read-only
/// profile of a public-domain author, so a new owner can try styles before
/// adding their own writing. It holds only that author's demo samples.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WritingProfile {
    pub id: WritingProfileId,
    pub name: String,
    pub created_at: Timestamp,
    /// The demo person's key in the bundled seed (`franklin`); `None` for
    /// the owner's own profiles.
    pub demo_key: Option<String>,
}

impl WritingProfile {
    pub fn is_demo(&self) -> bool {
        self.demo_key.is_some()
    }
}

/// A profile name as the owner typed it: trimmed, one line, 1–60 characters.
pub fn profile_name(raw: &str) -> Result<String, DomainError> {
    let name = raw.trim();
    let chars = name.chars().count();
    if chars == 0 || chars > MAX_PROFILE_NAME_CHARS || name.chars().any(char::is_control) {
        return Err(DomainError::InvalidProfileName {
            max: MAX_PROFILE_NAME_CHARS,
        });
    }
    Ok(name.to_owned())
}

/// What the owner imports. Everything else is decided here.
#[derive(Debug, Clone)]
pub struct SampleInput<'a> {
    pub profile: WritingProfileId,
    pub origin: SampleOrigin,
    /// An explicit title; otherwise one is derived from the file name or text.
    pub title: Option<&'a str>,
    pub text: &'a str,
    pub written_at: Option<Timestamp>,
    pub authorship: Authorship,
    pub label: Option<StyleLabel>,
}

/// Fresh ids for one sample, from the id-generator port.
#[derive(Debug, Clone, Copy)]
pub struct SampleIds {
    pub sample: WritingSampleId,
    pub source: SourceId,
    pub segment: SegmentId,
}

/// Everything one import creates. Persist it atomically.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedSample {
    pub source: Source,
    pub segment: SourceSegment,
    pub sample: WritingSample,
}

/// Validate one sample and build its records.
///
/// Rules:
/// - The text is kept exactly as written: never trimmed or rewritten.
/// - It must contain more than whitespace, stay under [`MAX_SAMPLE_CHARS`]
///   and be text (no NUL bytes; files must have decoded as UTF-8).
/// - Files must be `.txt` or `.md` with a sane path.
/// - Authorship is what the owner stated; the sample starts **Private Only**
///   (a bundled demo sample starts public: it is public-domain text).
pub fn import_sample(
    input: SampleInput<'_>,
    now: Timestamp,
    ids: SampleIds,
) -> Result<ImportedSample, DomainError> {
    let problem = |p| DomainError::InvalidSample(p);
    if let SampleOrigin::File { path } = &input.origin {
        let bad_path = path.trim().is_empty()
            || path.chars().count() > MAX_PATH_CHARS
            || path.chars().any(char::is_control);
        if bad_path {
            return Err(problem(SampleProblem::InvalidPath));
        }
        if !is_supported_file(path) {
            return Err(problem(SampleProblem::UnsupportedFileType));
        }
    }
    let text = input.text;
    if text.trim().is_empty() {
        return Err(problem(SampleProblem::Empty));
    }
    if text.chars().count() > MAX_SAMPLE_CHARS {
        return Err(problem(SampleProblem::TooLong));
    }
    // A file that was not UTF-8 arrives with replacement characters.
    let undecodable = matches!(input.origin, SampleOrigin::File { .. }) && text.contains('\u{FFFD}');
    if text.contains('\0') || undecodable {
        return Err(problem(SampleProblem::NotText));
    }

    let title = input
        .title
        .map(clean_title)
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| derive_title(&input.origin, text));
    let content_hash = ContentHash::of_text(text);
    // Bundled demo writing is already public (ADR 0012); everything else
    // starts private.
    let scope = match input.origin {
        SampleOrigin::Demo { .. } => PrivacyScope::PublicContentApproved,
        _ => PrivacyScope::PrivateOnly,
    };

    Ok(ImportedSample {
        source: Source {
            id: ids.source,
            kind: SourceKind::WritingSample,
            content_hash: content_hash.clone(),
            imported_at: now,
            author: input.authorship,
            processing_status: ProcessingStatus::Captured,
            scope,
        },
        segment: SourceSegment {
            id: ids.segment,
            source_id: ids.source,
            index: 0,
            text: text.to_owned(),
            actual_author: input.authorship,
        },
        sample: WritingSample {
            id: ids.sample,
            profile: input.profile,
            source_id: ids.source,
            segment_id: ids.segment,
            title,
            origin: input.origin,
            written_at: input.written_at,
            imported_at: now,
            content_hash,
            authorship: input.authorship,
            label: input.label,
            scope,
        },
    })
}

/// One line, collapsed whitespace, at most [`MAX_TITLE_CHARS`].
pub fn clean_title(raw: &str) -> String {
    truncate(&collapse_whitespace(raw), MAX_TITLE_CHARS)
}

/// The file name without extension, or the first non-empty line.
fn derive_title(origin: &SampleOrigin, text: &str) -> String {
    if let SampleOrigin::File { path } = origin {
        let name = file_name(path);
        let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
        let title = clean_title(stem);
        if !title.is_empty() {
            return title;
        }
    }
    let first_line = text.lines().find(|l| !l.trim().is_empty()).unwrap_or_default();
    // Markdown headings read better without their `#`.
    clean_title(first_line.trim_start().trim_start_matches('#'))
}

/// A short single-line excerpt for lists.
pub fn preview(text: &str) -> String {
    truncate(&collapse_whitespace(text), PREVIEW_CHARS)
}

fn collapse_whitespace(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_owned();
    }
    let cut: String = s.chars().take(max_chars - 1).collect();
    format!("{}…", cut.trim_end())
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    fn ids() -> SampleIds {
        SampleIds {
            sample: WritingSampleId::from_uuid(Uuid::from_u128(1)),
            source: SourceId::from_uuid(Uuid::from_u128(2)),
            segment: SegmentId::from_uuid(Uuid::from_u128(3)),
        }
    }

    fn now() -> Timestamp {
        Timestamp::new(1_794_909_600_000, 60).unwrap()
    }

    fn file(path: &str, text: &'static str) -> SampleInput<'static> {
        SampleInput {
            profile: WritingProfileId::DEFAULT,
            origin: SampleOrigin::File { path: path.into() },
            title: None,
            text,
            written_at: None,
            authorship: Authorship::User,
            label: None,
        }
    }

    fn err(input: SampleInput<'_>) -> DomainError {
        import_sample(input, now(), ids()).unwrap_err()
    }

    #[test]
    fn import_keeps_text_exactly_and_links_records() {
        let text = "  # Lancement\n\nOn a livré la v2 aujourd’hui.  \n";
        let s = import_sample(file("posts/2024/launch.md", text), now(), ids()).unwrap();
        assert_eq!(s.segment.text, text);
        assert_eq!(s.sample.content_hash, ContentHash::of_text(text));
        assert_eq!(s.source.content_hash, s.sample.content_hash);
        assert_eq!(s.source.kind, SourceKind::WritingSample);
        assert_eq!(s.segment.source_id, s.source.id);
        assert_eq!(s.sample.source_id, s.source.id);
        assert_eq!(s.sample.segment_id, s.segment.id);
        assert_eq!(s.sample.title, "launch");
        assert_eq!(s.sample.origin.path(), Some("posts/2024/launch.md"));
    }

    #[test]
    fn samples_start_private_with_the_stated_authorship() {
        for authorship in Authorship::ALL {
            let input = SampleInput {
                authorship,
                ..file("a.txt", "x")
            };
            let s = import_sample(input, now(), ids()).unwrap();
            assert_eq!(s.sample.scope, PrivacyScope::PrivateOnly);
            assert_eq!(s.source.scope, PrivacyScope::PrivateOnly);
            assert_eq!(s.sample.authorship, authorship);
            assert_eq!(s.source.author, authorship);
            assert_eq!(s.segment.actual_author, authorship);
            assert_eq!(s.sample.is_style_eligible(), authorship == Authorship::User);
        }
    }

    #[test]
    fn empty_long_and_binary_text_is_rejected() {
        assert_eq!(
            err(file("a.txt", " \n\t")),
            DomainError::InvalidSample(SampleProblem::Empty)
        );
        let long: &'static str = "é".repeat(MAX_SAMPLE_CHARS + 1).leak();
        assert_eq!(
            err(file("a.txt", long)),
            DomainError::InvalidSample(SampleProblem::TooLong)
        );
        let ok: &'static str = "é".repeat(MAX_SAMPLE_CHARS).leak();
        assert!(import_sample(file("a.txt", ok), now(), ids()).is_ok());
        assert_eq!(
            err(file("a.txt", "PK\0\0")),
            DomainError::InvalidSample(SampleProblem::NotText)
        );
        assert_eq!(
            err(file("a.txt", "caf\u{FFFD}")),
            DomainError::InvalidSample(SampleProblem::NotText)
        );
    }

    #[test]
    fn only_text_markdown_and_pdf_files_are_imported() {
        for ok in ["a.txt", "notes/B.MD", "x.markdown", "dir.v2/essay.md", "cv.PDF"] {
            assert!(is_supported_file(ok), "{ok}");
        }
        for bad in ["a.docx", ".md", "README", "notes.md/", "a.md.zip"] {
            assert!(!is_supported_file(bad), "{bad}");
        }
        assert_eq!(
            err(file("photo.jpg", "x")),
            DomainError::InvalidSample(SampleProblem::UnsupportedFileType)
        );
        assert_eq!(
            err(file("  ", "x")),
            DomainError::InvalidSample(SampleProblem::InvalidPath)
        );
        assert_eq!(
            err(file("a\nb.txt", "x")),
            DomainError::InvalidSample(SampleProblem::InvalidPath)
        );
    }

    #[test]
    fn titles_come_from_input_file_name_or_first_line() {
        let pasted = |title: Option<&'static str>, text: &'static str| SampleInput {
            profile: WritingProfileId::DEFAULT,
            origin: SampleOrigin::Pasted,
            title,
            text,
            written_at: None,
            authorship: Authorship::Unknown,
            label: Some(StyleLabel::Social),
        };
        let t = |input| import_sample(input, now(), ids()).unwrap().sample.title;
        assert_eq!(t(pasted(Some("  Mon   post  "), "x")), "Mon post");
        assert_eq!(t(pasted(Some("   "), "\n\n## Titre\nCorps")), "Titre");
        assert_eq!(t(pasted(None, "Salut !\nÇa va ?")), "Salut !");
        let long: &'static str = "mot ".repeat(100).leak();
        let title = t(pasted(None, long));
        assert_eq!(title.chars().count(), MAX_TITLE_CHARS);
        assert!(title.ends_with('…'));
        assert_eq!(t(file("2024/Lettre à Paul.md", "x")), "Lettre à Paul");
    }

    #[test]
    fn preview_is_one_short_line() {
        assert_eq!(preview("a\n\n  b\tc"), "a b c");
        let p = preview(&"x".repeat(1000));
        assert_eq!(p.chars().count(), PREVIEW_CHARS);
    }

    #[test]
    fn codes_round_trip() {
        for l in StyleLabel::ALL {
            assert_eq!(l.code().parse::<StyleLabel>(), Ok(l));
        }
        assert!("blog".parse::<StyleLabel>().is_err());
        assert_eq!(SampleOrigin::from_parts("pasted", None), Ok(SampleOrigin::Pasted));
        assert_eq!(
            SampleOrigin::from_parts("file", Some("a.md".into())),
            Ok(SampleOrigin::File { path: "a.md".into() })
        );
        assert!(SampleOrigin::from_parts("file", None).is_err());
        assert_eq!(
            SampleOrigin::from_parts("demo", Some("https://example.org/a".into())),
            Ok(SampleOrigin::Demo {
                source: "https://example.org/a".into()
            })
        );
        assert!(SampleOrigin::from_parts("demo", None).is_err());
        assert_eq!(
            SourceKind::WritingSample.code().parse(),
            Ok(SourceKind::WritingSample)
        );
    }

    #[test]
    fn profile_names_are_trimmed_single_lines_of_at_most_60_chars() {
        assert_eq!(profile_name("  Work ").unwrap(), "Work");
        assert!(profile_name("").is_err());
        assert!(profile_name("a\nb").is_err());
        assert!(profile_name(&"x".repeat(61)).is_err());
        assert_eq!(profile_name(&"é".repeat(60)).unwrap().chars().count(), 60);
    }
}
