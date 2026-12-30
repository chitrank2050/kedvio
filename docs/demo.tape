# Run from the repository root with the current Kedvio release on PATH.
# Recording only reads a source file in this repository and changes no settings.
Output assets/demo.gif
Require kedvio
Set Shell "bash"
Set FontSize 17
Set Width 1260
Set Height 470
Set Framerate 20
Set TypingSpeed 35ms
Set Padding 24
Hide
Type "export PS1='$ '; clear"
Enter
Show
Type "# How does Kedvio delete a receipt? The file is long:"
Enter
Type "wc -l src/state/receipt.rs"
Enter
Sleep 1500ms
Type 'kedvio outline src/state/receipt.rs | grep "pub fn"'
Enter
Sleep 3s
Type "# So read lines 141 to 147, and leave the other 176."
Enter
Type "sed -n 141,147p src/state/receipt.rs"
Enter
Sleep 6s
