# Contributing

Bug reports, testing on consoles and pull requests are welcome.

- **No game files.** No textures, sounds, models, jars, decompiled code or packs, and nothing made from them, in
  commits, issues or attachments.
- **Only code you may give away.** What you contribute is under the [MIT license](LICENSE), like the rest. Nothing from leaked or Nintendo SDK sources. Name the
  source of anything adapted, and add it to `THIRD_PARTY_NOTICES.md`.
- **No secrets or personal details**: no tokens, `account.dat`, `.env`, server addresses or home folder paths. Look at
  the name and email address in your commits as well; GitHub can give you a private one.
- **No other project's app ID**, in code or in instructions.

Before a pull request: build the app, try the change in Cemu with the interpreter, and say whether it ran on a console.
If you touched `vendor/horizon`, run its [tests](docs/development.md#tests) and add the file to the list in its README.
Keep changes small, and match the style of the code around them. If you changed a shader, commit the `.gsh` too.

Changes to the Rust compiler or its standard library don't belong here. They go to their own projects, by their rules.
