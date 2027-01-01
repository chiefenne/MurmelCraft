- **Temperatures in °C, and values in your units.** A temperature shows in
  °C now, not in kelvin: on the colour bar, in Min and Max, iso values,
  probes, Properties, plots and exported pictures. Click the quantity on
  top of a colour bar and *Unit* switches to another common unit of it
  (K, °C, °F; Pa, bar, psi; m/s, km/h, …; 16 quantities); *Keep … as my
  default* keeps it, and Settings, *Units* lists your defaults. Everything
  else stays in SI: files, CSV, formulas and the numbers of the tools.
  Tools: `display.set_unit`, `settings.set_units`; session format 1.55.
- **A new version asks about your settings.** At its first start another
  version of MurmelCraft asks once whether to keep the settings it finds or
  to start with the built-in ones; a copy of the old files stays beside
  them either way. Tool: `settings.carry_over`. Settings saved before this
  version say no version, so the first start after the update asks too.
- **One part of settings.toml that cannot be read** no longer resets the
  rest: only that part starts from its default.
