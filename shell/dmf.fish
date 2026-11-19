function dmf --description "Open a dirmark bookmark in Finder"
    switch $argv[1]
        case --
            # Captured below: `dmf -- name` reaches names like `list` or `-x`
        case edit list help '-*'
            # Flags and non-path subcommands: nothing to capture
            command dirmark $argv
            return
    end
    set -l dir (command dirmark $argv)
    or return
    if not test -d $dir
        echo "dmf: directory not found: $dir" >&2
        return 1
    end
    open $dir
end
