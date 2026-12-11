## Why

A purge compared paths as text and split file names at newlines. Equal paths, symbolic links and odd names caused data loss.

## What Changes

- Compare configuration files by identity, so equal paths and symbolic links match.
- Handle each name as one unit, so a newline in a name cannot make the script delete another file.
