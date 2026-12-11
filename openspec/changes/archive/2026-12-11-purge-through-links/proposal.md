## Why

The review found three gaps in the purge. The `ls` fallback misread a link name that holds ` -> `. A configuration link inside the state directory was removed. A state directory that is a link kept its data.

## What Changes

- Walk each path one name at a time and check the place of every name, links included.
- Read a link with `ls -ld` by its known name when `readlink` is missing.
- Remove the directory that a state or cache link names, and the link. Refuse when that directory holds the home directory.
