function dm --description "Navigate to a dirmark bookmark"
    switch $argv[1]
        # Pass through anything that isn't a path lookup. Not '-*': `dm -- name`
        # must still capture, since `--` reaches names like `list` or `-x`
        case edit list help -h --help -V --version
            command dirmark $argv
            return
    end
    set -l dir (command dirmark $argv)
    or return
    if functions -q __zoxide_cd
        __zoxide_cd $dir
    else
        cd $dir
    end
end
