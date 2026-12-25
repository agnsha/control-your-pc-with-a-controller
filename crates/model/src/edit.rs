/// A change to the text being typed.
///
/// In the typing test these change the text in the window. In the full app
/// the sender turns the same changes into real typing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextEdit {
    /// Type these characters where the caret is.
    Type(String),
    /// Remove this many characters before the caret.
    Erase(usize),
    /// Press and let go of Enter.
    Enter,
}
