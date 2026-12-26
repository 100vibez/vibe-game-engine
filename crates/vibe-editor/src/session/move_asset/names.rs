//! The names that a renamed or moved asset may have (REQ-EDITOR-276, "Names").
//!
//! The rules are those of the strictest system that a project may be opened on, and they are
//! the same everywhere: a name that works on one computer works on the others.
//!
//! Whether a name is taken is a question for the disk, see `plan.rs`.

use std::fmt;

/// The characters that a file name of Windows cannot have.
const REFUSED: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

/// Why a name is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NameError {
    /// The name has no character.
    Empty,
    /// The name begins with a dot, which hides the file.
    LeadingDot,
    /// The name begins with a space, which nobody sees.
    LeadingSpace,
    /// The name ends with a dot or a space, which Windows takes off.
    TrailingDotOrSpace,
    /// The name has a character that a system refuses, or a control character.
    Character(char),
    /// The name before its first dot is that of a device of Windows, such as `CON`.
    Device(String),
    /// The name ends in `.vmeta`, which the settings of an asset have.
    Metadata,
    /// The name has another extension than the file.
    Extension {
        /// The extension of the file, without its dot.
        kept: String,
    },
}

impl fmt::Display for NameError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(out, "Give a name"),
            Self::LeadingDot => write!(out, "A name cannot begin with a dot"),
            Self::LeadingSpace => write!(out, "A name cannot begin with a space"),
            Self::TrailingDotOrSpace => write!(out, "A name cannot end with a dot or a space"),
            Self::Character(refused) if refused.is_control() => {
                write!(out, "A name cannot have a control character")
            }
            Self::Character(refused) => write!(out, "A name cannot have the character {refused}"),
            Self::Device(stem) => write!(out, "Windows keeps the name {stem} for a device"),
            Self::Metadata => write!(out, "Names that end in .vmeta are for import settings"),
            Self::Extension { kept } if kept.is_empty() => {
                write!(
                    out,
                    "The file has no extension, and a new name cannot give it one"
                )
            }
            Self::Extension { kept } => write!(out, "The name has to end in .{kept}"),
        }
    }
}

impl std::error::Error for NameError {}

/// Checks one new part of a path, the name of a folder or of a file.
///
/// # Errors
///
/// The first rule that the name breaks.
pub fn check_name(name: &str) -> Result<(), NameError> {
    if name.is_empty() {
        return Err(NameError::Empty);
    }
    let refused = |c: &char| c.is_control() || REFUSED.contains(c);
    if let Some(refused) = name.chars().find(refused) {
        return Err(NameError::Character(refused));
    }
    if name.starts_with('.') {
        return Err(NameError::LeadingDot);
    }
    if name.starts_with(' ') {
        return Err(NameError::LeadingSpace);
    }
    if name.ends_with(['.', ' ']) {
        return Err(NameError::TrailingDotOrSpace);
    }
    // Windows takes `con .txt` for the device too.
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    if is_device(stem) {
        return Err(NameError::Device(stem.to_owned()));
    }
    if name.to_ascii_lowercase().ends_with(".vmeta") {
        return Err(NameError::Metadata);
    }
    Ok(())
}

/// Checks the new name of the file `old`, which keeps its extension as it is written.
///
/// # Errors
///
/// As [`check_name`], and [`NameError::Extension`].
pub fn check_file_name(old: &str, new: &str) -> Result<(), NameError> {
    check_name(new)?;
    let kept = extension(old);
    if extension(new) != kept {
        return Err(NameError::Extension {
            kept: kept.to_owned(),
        });
    }
    Ok(())
}

fn extension(name: &str) -> &str {
    name.rsplit_once('.').map_or("", |(_, extension)| extension)
}

/// The names that Windows keeps, by <https://learn.microsoft.com/en-us/windows/win32/fileio/naming-a-file>.
/// `COM0` is none of them.
fn is_device(stem: &str) -> bool {
    let stem = stem.to_ascii_uppercase();
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    let port = stem.strip_prefix("COM").or(stem.strip_prefix("LPT"));
    port.is_some_and(|port| {
        matches!(port, "¹" | "²" | "³") || matches!(port.as_bytes(), [b'1'..=b'9'])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_276_names_that_a_system_refuses_are_refused() {
        let cases = [
            ("", NameError::Empty),
            (".rock.png", NameError::LeadingDot),
            (" rock.png", NameError::LeadingSpace),
            ("rock.", NameError::TrailingDotOrSpace),
            ("rock ", NameError::TrailingDotOrSpace),
            ("a\nb.png", NameError::Character('\n')),
            ("a/b.png", NameError::Character('/')),
            ("con.png", NameError::Device("con".to_owned())),
            ("Lpt9", NameError::Device("Lpt9".to_owned())),
            ("com¹.png", NameError::Device("com¹".to_owned())),
            ("LPT³", NameError::Device("LPT³".to_owned())),
            ("NUL .png", NameError::Device("NUL".to_owned())),
            ("rock.png.VMeta", NameError::Metadata),
        ];
        for (name, why) in cases {
            assert_eq!(check_name(name), Err(why), "{name:?}");
        }
        for refused in REFUSED {
            let name = format!("a{refused}b.png");
            assert_eq!(check_name(&name), Err(NameError::Character(refused)));
        }
        for name in [
            "rock.png",
            "com0.png",
            "com⁴.png",
            "COM10",
            "console.png",
            "Stein ä.png",
        ] {
            assert_eq!(check_name(name), Ok(()), "{name:?}");
        }
    }

    #[test]
    fn req_editor_276_a_file_keeps_its_extension() {
        assert_eq!(check_file_name("rock.png", "big.rock.png"), Ok(()));
        for new in ["rock.jpg", "rock.PNG", "rock"] {
            let kept = "png".to_owned();
            let refused = check_file_name("rock.png", new);
            assert_eq!(refused, Err(NameError::Extension { kept }), "{new}");
        }
        assert!(check_file_name("LICENCE", "LICENCE.txt").is_err());
    }
}
