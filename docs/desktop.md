# Desktop window

`stackr gui` downloads the Linux window from the same GitHub release as the CLI, installs it to `~/.local/bin`, and opens it. The next run just opens it.

```sh
stackr gui
```

The window runs the `stackr` command. It does not install tools by itself, and it does not run `sudo`. When a command needs a password, the window asks for it and the CLI passes that one line to the system `sudo`.

It needs a normal Linux desktop, Wayland or X11. It does not need a compiler.

## Pages

- **Dashboard.** Counts of apps, updates, and doctor issues. Each count opens the matching list.
- **Apps.** Filter and sort. A card shows the description and only the actions that match that app: enable, install, check, update, pin, uninstall.
- **Doctor.** Each issue names the command its button will run.
- **Setup.** Pick apps by category, then review the plan before it runs.
- **Stacks.** Add a directory or a git URL, sync, or remove. The preview is shown first.
- **Settings.** The stackr directory, and check or update for the CLI.

A command replaces the page with its plan. Enter runs it. Escape cancels. While it runs, the output stays on the latest line. When it finishes, the list reloads.

## Keyboard

Ctrl+1 through Ctrl+6 switch pages. Ctrl+F focuses search. Ctrl+R reloads. Escape clears search. Ctrl+V pastes one line. Ctrl+W deletes a word. Ctrl+U clears the field.
