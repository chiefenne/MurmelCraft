- **Kraxn on Windows asks for administrator rights again** (Foehncraft
  #408): started by a double click, Kraxn could not start any helper
  program (os error 50), so it thought it had no rights even when run as
  administrator and then could not show the UAC prompt (KRX008). Kraxn now
  checks its rights from its own process token and shows the UAC prompt
  itself (ShellExecuteEx), with no PowerShell in between. When the prompt
  is refused or cannot open, the message says why and points to "Only for
  you", which installs into your own folder without administrator rights.
