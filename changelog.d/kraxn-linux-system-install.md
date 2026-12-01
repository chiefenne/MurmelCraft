- Kraxn, Linux system install: the default folder is the suite folder
  `/opt/foehncraft/<Title>/<version>` (earlier installs below
  `/opt/<Title>` are still found); the root step runs with umask 022 so a
  user umask such as 0007 no longer breaks the result file or the folders;
  a missing polkit agent or a refused request is explained, with
  `sudo kraxn text` as the way out. Who may read the install is set by
  Kraxn, not by the umask: every user (755/644, default), one group
  (750/640) or modes of your own, in the window, in text mode and in the
  plan (`permissions`, `group`, `dir_mode`, `file_mode`); macOS and Linux.
