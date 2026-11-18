function dmf --description "Open a dirmark bookmark in Finder"
    switch $argv[1]
        case edit list help -h --help -V --version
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
