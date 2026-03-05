function dmf --description "Open a dirmark bookmark in Finder"
    set -l dir (command dirmark $argv)
    or return
    if not test -d $dir
        echo "dmf: directory not found: $dir" >&2
        return 1
    end
    open $dir
end
