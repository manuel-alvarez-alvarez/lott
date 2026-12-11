#!/bin/sh
# Install lott from this checkout, or remove it.
# Usage: install.sh [--prefix <dir>] [--uninstall [--purge]] [--help]
set -eu

usage() {
    cat <<'USAGE'
Usage: scripts/install.sh [--prefix <dir>]
       scripts/install.sh --uninstall [--prefix <dir>] [--purge]
       scripts/install.sh --help

Install lott from this checkout into <dir> (default: ~/.local/bin).

Options:
  --prefix <dir>  The directory of the program.
  --uninstall     Remove lott from the directory. The state, cache and
                  configuration files stay.
  --purge         With --uninstall, also remove the state and cache
                  directories of lott. The configuration file stays.
                  When the configuration file is inside one of them,
                  the script fails and removes nothing.
  --help          Print this usage.
USAGE
}

fail() {
    printf 'install.sh: %s\n' "$1" >&2
    exit 1
}

bad_usage() {
    printf 'install.sh: %s\n' "$1" >&2
    usage >&2
    exit 2
}

# Set link to the target of the symbolic link $1. Use readlink where it exists, else ls -ld.
# ls -ld prints "<mode> ... $1 -> <target>", so the script strips the known name, not the first " -> ".
# A trailing x keeps a final newline of the target through the command substitution.
read_link() {
    if command -v readlink >/dev/null 2>&1; then
        link=$(readlink -- "$1" && printf x) || return 1
    else
        link=$(ls -ld -- "$1" && printf x) || return 1
        case $link in
            *" $1 -> "*) link=${link#*" $1 -> "} ;;
            *) return 1 ;;
        esac
    fi
    link=${link%x}
    link=${link%?}
}

# Walk path $1 one name at a time and follow each symbolic link, as the kernel does.
# Call function $2 with the physical location of each name on the way, links included.
# Set walked to the physical path at the end. A missing name stays as written.
walk() {
    walk_rest=$1
    walk_seen=0
    case $walk_rest in
        /*) walked= ;;
        *) walked=$(pwd -P && printf x) || return 1; walked=${walked%x}; walked=${walked%?}
           [ "$walked" != / ] || walked= ;;
    esac
    while [ -n "$walk_rest" ]; do
        case $walk_rest in
            */*) walk_name=${walk_rest%%/*}; walk_rest=${walk_rest#*/} ;;
            *) walk_name=$walk_rest; walk_rest= ;;
        esac
        case $walk_name in
            '' | .) continue ;;
            ..) walked=${walked%/*}; continue ;;
        esac
        "$2" "$walked/$walk_name" || return 1
        if [ -L "$walked/$walk_name" ]; then
            walk_seen=$((walk_seen + 1))
            [ "$walk_seen" -le 40 ] || return 1
            read_link "$walked/$walk_name" || return 1
            case $link in /*) walked= ;; esac
            walk_rest=$link${walk_rest:+/$walk_rest}
        else
            walked=$walked/$walk_name
        fi
    done
    [ -n "$walked" ] || walked=/
}

no_check() { :; }

# Fail when location $1 is a purged directory or is inside one.
check_config() {
    for walk_dir in "$real_state" "$link_state" "$real_cache" "$link_cache"; do
        case $1 in
            "$walk_dir" | "$walk_dir"/*)
                fail "the configuration path $config reaches $1, which --purge would delete. Move the configuration file, then run the script again. Nothing was removed." ;;
        esac
    done
}

# Fail when the purge of directory $1 would remove / or the home directory.
check_purge() {
    # The root needs its own test: "$1"/* would be //*, which matches no path.
    [ "$1" != / ] || fail "--purge would remove /. Nothing was removed."
    case $real_home/ in
        "$1"/*) fail "--purge would remove $1, which holds the home directory. Nothing was removed." ;;
    esac
}

prefix=
uninstall=0
purge=0
while [ $# -gt 0 ]; do
    case $1 in
        --help) usage; exit 0 ;;
        --uninstall) uninstall=1 ;;
        --purge) purge=1 ;;
        --prefix)
            [ $# -ge 2 ] || bad_usage "--prefix needs a directory"
            prefix=$2
            shift
            ;;
        --prefix=*) prefix=${1#--prefix=} ;;
        *) bad_usage "unknown option: $1" ;;
    esac
    shift
done

[ "$purge" -eq 0 ] || [ "$uninstall" -eq 1 ] || bad_usage "--purge needs --uninstall"
if [ -z "$prefix" ]; then
    [ -n "${HOME:-}" ] || fail "HOME is not set"
    prefix=$HOME/.local/bin
fi

if [ "$uninstall" -eq 1 ]; then
    if [ "$purge" -eq 1 ]; then
        [ -n "${HOME:-}" ] || fail "HOME is not set"
        state=${XDG_STATE_HOME:-$HOME/.local/state}/lott
        cache=${XDG_CACHE_HOME:-$HOME/.cache}/lott
        config=${LOTT_CONFIG:-${XDG_CONFIG_HOME:-$HOME/.config}/lott/config.toml}
        # Check before any removal, so that a refusal deletes nothing.
        # Each directory has two paths: its resolved path, and the place of its name, which can be a link.
        walk "$HOME" no_check || fail "cannot resolve $HOME"
        real_home=$walked
        walk "$state" no_check || fail "cannot resolve $state"
        real_state=$walked
        walk "${state%/lott}" no_check || fail "cannot resolve $state"
        link_state=${walked%/}/lott
        walk "$cache" no_check || fail "cannot resolve $cache"
        real_cache=$walked
        walk "${cache%/lott}" no_check || fail "cannot resolve $cache"
        link_cache=${walked%/}/lott
        for dir in "$real_state" "$link_state" "$real_cache" "$link_cache"; do
            check_purge "$dir"
        done
        walk "$config" check_config || fail "cannot resolve $config"
        check_config "$walked"
    fi
    rm -f "$prefix/lott"
    printf 'Removed %s/lott\n' "$prefix"
    if [ "$purge" -eq 1 ]; then
        # Remove the resolved directories, then each link that named them.
        rm -rf -- "$real_state" "$real_cache"
        [ ! -L "$link_state" ] || rm -f -- "$link_state"
        [ ! -L "$link_cache" ] || rm -f -- "$link_cache"
        printf 'Removed %s and %s\n' "$state" "$cache"
    fi
    exit 0
fi

command -v cargo >/dev/null 2>&1 || fail "cargo is not installed. Install Rust from https://rustup.rs and run this script again."

root=$(cd "$(dirname "$0")/.." && pwd)
(cd "$root" && cargo build --release --locked -p lott)
target=${CARGO_TARGET_DIR:-$root/target}
# Cargo runs in the checkout, so a relative target directory is relative to it.
case $target in /*) ;; *) target=$root/$target ;; esac
built=$target/release/lott
[ -f "$built" ] || fail "the build did not make $built"

mkdir -p "$prefix"
cp "$built" "$prefix/lott.tmp.$$"
chmod 755 "$prefix/lott.tmp.$$"
mv -f "$prefix/lott.tmp.$$" "$prefix/lott"
printf 'Installed %s/lott\n' "$prefix"

case ":${PATH:-}:" in
    *":$prefix:"*) ;;
    *) printf 'warning: %s is not in PATH. Add it to PATH to run lott.\n' "$prefix" >&2 ;;
esac
