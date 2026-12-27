function dm --description "Navigate to a dirmark bookmark"
    # Non-path subcommands: nothing to capture
    if contains -- "$argv[1]" edit list help
        command dirmark $argv
        return
    end
    # Nor with an option, even after a name (`dm name --help`). Anything after
    # `--` is a name: `dm -- name` reaches names like `list` or `-x`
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
    if functions -q __zoxide_cd
        __zoxide_cd $dir
    else
        cd $dir
    end
end
