function dmf --description "Open a dirmark bookmark in Finder"
    # Non-path subcommands: nothing to capture
    if contains -- "$argv[1]" edit list help
        command dirmark $argv
        return
    end
    # Nor with an option, even after a name (`dmf name --help`). Anything after
    # `--` is a name: `dmf -- name` reaches names like `list` or `-x`
    for arg in $argv
        switch $arg
            case --
                break
            case '-*'
                command dirmark $argv
                return
        end
    end
    set -l dir (command dirmark $argv)
    or return
    if not test -d $dir
        echo "dmf: directory not found: $dir" >&2
        return 1
    end
    open $dir
end
