# Command-line programs

## bignetscreend

The session service. D-Bus starts it when a client asks for
`br.com.biglinux.BigNetScreen.Service`, and it exits a few minutes after the
last session ends.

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
