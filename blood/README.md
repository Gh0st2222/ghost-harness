# Ghost's window in Blood, a trial

The sessions, the chat and the message box, written in [Blood](https://blood-lang.org) and talking to the real engine through `ghost.exe --json`. Tried on Windows 11 with Blood 0.0.29 and LLVM 23.1.7 on 1 January 2027. It is not part of any release.

```
blood pkg lock
blood test
blood build -o ghost-ui.exe
```

It is started with `GHOST_EXE` (the engine), `GHOST_HOME` (where the sessions are) and `GHOST_PLACE` (the project folder).

Works: reading saved sessions, answers as they are written, steps that open, tables, code, bold, marking and copying text, messages of several lines, stopping, very long chats.

Not there in Blood's window on Windows yet: emoji in colour, Arabic and other text from right to left, files dropped on the window, notifications.

Still to do here: Ghost's own fonts, the real width of letters outside ASCII, links, pictures, and everything else the window of `app/ui` can do.

The built program opens a console window beside its own, until the subsystem in its header is set to 2.
