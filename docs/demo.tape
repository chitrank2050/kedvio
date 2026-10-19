# Run from the repository root after cargo build --release.
# Rendering reads a committed sample workspace and changes no client settings.
Output assets/demo.gif
Require kedvio
Set Shell "bash"
Set FontSize 18
Set Width 1000
Set Height 620
Set Framerate 20
Set TypingSpeed 35ms
Set Padding 20
Hide
Type "export PS1='$ '; clear"
Enter
Show
Type "kedvio --version"
Enter
Sleep 1s
Type "kedvio map docs/demo-workspace --max-tokens 300"
Enter
Sleep 4s
Hide
Type "clear"
Enter
Show
Type "kedvio pack docs/demo-workspace --format xml --max-tokens 600"
Enter
Sleep 5s
