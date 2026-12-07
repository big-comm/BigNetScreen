# Command-line programs

## bignetscreen

The window. Without arguments it opens; the options below print and exit
without a display.

| Option | Effect |
| --- | --- |
| `-h`, `--help` | Print the usage and exit. |
| `-V`, `--version` | Print the version and exit. |

## bignetscreend

The session service. D-Bus starts it when a client asks for
`br.com.biglinux.BigNetScreen.Service`, and it exits a few minutes after the
last session ends. A client can ask it to restart with `RestartWhenIdle`: it
then exits as soon as nothing is being shared, and the next call starts a fresh
process. With `--foreground` it ignores that request.

| Option | Effect |
| --- | --- |
| `--foreground` | Stay running when idle instead of exiting. |
| `-h`, `--help` | Print the usage and exit. |
| `-V`, `--version` | Print the build date the package is named by, and exit. |

| Exit status | Meaning |
| --- | --- |
| 0 | Stopped normally, or printed the help or version. |
| 1 | The service could not start, for example the session bus is unreachable. |
| 2 | An unknown argument; nothing started. |

## bignetscreenctl

A client of the same D-Bus interface the window uses. Any command starts the
service when it is not running. `-h`, `--help`, `help` or no command print the
usage.

| Command | Effect |
| --- | --- |
| `list` | The receivers found, one per line: id, name, kind, state, address, tab separated. |
| `status` | What the service is doing, in one line. |
| `watch` | The status again at every change, until interrupted. |
| `rescan` | Look for receivers again. |
| `discovery on`, `discovery off` | Look for receivers on its own, or only when asked with `rescan`. |
| `screens` | The screens the window can stream directly when the compositor allows it: connector and description. |
| `cast <id> [source]` | Share with a receiver; `source` is `screen` (default), `window` or `virtual`. The desktop's screen-sharing dialog asks what to share every time, because only the window casts without it. `virtual` gets the virtual screen that dialog offers, at the size the desktop chooses, or the desktop's refusal. `screen:<connector>` is refused: the dialog cannot be told a screen. |
| `stop` | End whatever is running. |
| `restart` | Restart the service as soon as nothing is being shared, so it loads a runtime installed since it started, such as NDI. A share in progress is never cut. |
| `send <id> <file>...` | Send files to a receiver. |
| `media play`, `pause`, `toggle-pause`, `next`, `mute`, `unmute` | Control what is playing. |
| `media seek <seconds>` | Move back (negative) or forward. |
| `media seek-to <seconds>` | Move to a position from the start. |
| `media volume <level>` | Set the volume, from 0 to 1. |
| `media remove <file>` | Take a file off the queue. |

Text that came from the network (receiver ids and names, error details) is
printed with its control characters escaped.

| Exit status | Meaning |
| --- | --- |
| 0 | Done, or printed the usage. |
| 1 | The session bus or the service is unreachable, or the service refused. |
| 2 | A usage error: an unknown command or a missing or malformed argument. Nothing was sent to the service. |
