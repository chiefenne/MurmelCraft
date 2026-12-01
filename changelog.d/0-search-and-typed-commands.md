- **Search on S** (also Ctrl + K, and the *Search or ask* box at the top):
  finds every command, the patches, zones and other items of the model
  tree, the saved views, the sections of Settings and the help pages,
  with typos forgiven (`slcie` finds *Slice*) and what you chose lately
  first. A patch or zone found offers select, fit, hide and show only;
  a command that does not apply now shows grey; F1 opens a row's help.
- **Typed commands**: a short verb with its values runs at once,
  `slice z 0.3`, `threshold 70`, `view top`, `hide outlet`,
  `open ~/case/foehncraft.vtkhdf`, or any tool by its id with
  `name=value` (`slice.set axis=y count=3`); Tab opens a form of the
  tool's fields, filled with the values used last time.
- Arrow up brings back the lines typed before; the last 200 lines and
  choices are kept in `search-history.toml` (tools `search.history`,
  `search.clear_history`).
