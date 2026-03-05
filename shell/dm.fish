function dm --description "Navigate to a dirmark bookmark"
    switch $argv[1]
        case edit list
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
