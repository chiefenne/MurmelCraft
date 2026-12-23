# The finned pipe pictures of the gallery

`assets/readme/finned-pipe-efficiency.png` and
`assets/readme/finned-pipe-temperature.png` show the case the chat sets up
in [docs/chat.md](../../docs/chat.md#an-example-a-pipe-with-fins): KoflCraft's
`finned_pipe` template (KoflCraft `f6d8e18`, 165,168 cells), the starter
`finned_pipe.toml` in FoehnCraft 2.2.0 (converged in 197 iterations) and the
starter `fin_efficiency.py`.

The test that goes through these steps with a scripted assistant keeps its
project folder, `target/fence-tests/showcase-…`, when `MURMEL_KEEP` is set
(about 10 minutes on 4 threads):

    MURMEL_SHOWCASE_STEPS=400 MURMEL_KEEP=1 MURMEL_STARTER_PYTHON=python3 \
    MURMEL_KOFL=/path/to/kofl MURMEL_FOEHN=/path/to/foehn \
      cargo test -p murmel-chat --all-features --test showcase -- --nocapture

In that folder:

    murmel run --script /path/to/MurmelCraft/tools/readme-finned-pipe/finned-pipe.json

writes both pictures.
