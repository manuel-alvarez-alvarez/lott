## Decisions

- **Walk each name.** The script follows a path one name at a time, as the kernel does. It checks the place of each name on the way, so a link inside a purged directory also counts. Options: check only the final path, or check each place. The review showed that the final path misses a link inside the state directory.
- **Link directories.** When the state or cache path is a link to a directory, `--purge` removes that directory and the link. The review asked for the resolved directory to go.
- **Guard.** The script refuses a purge of `/`, of the home directory or of a directory that holds it. Reason: a link to such a directory would make `--purge` delete user data that is not `lott` data.
