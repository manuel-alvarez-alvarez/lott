## Decisions

- **Refuse, do not keep.** The user decided this. Keeping one file inside a removed tree made the script complex and caused data loss in edge cases.
- **Configuration path.** The script checks the first that is set: `LOTT_CONFIG`, `$XDG_CONFIG_HOME/lott/config.toml`, `~/.config/lott/config.toml`. This is the order of the capability `configuration`. The script has no `--config` option, so that source does not apply. The check runs whether or not the file exists. Reason: a later `lott` run would write it there.
- **Resolution.** The script resolves an existing directory with `cd -P` and `pwd -P`. It follows a link file with `readlink`, or with `ls -ld` where `readlink` is missing. A missing part stays as written after its resolved parent. It does not use `test -ef`, as the user asked.
- **Check before removal.** The check runs before the script removes the program, so a refusal removes nothing.
