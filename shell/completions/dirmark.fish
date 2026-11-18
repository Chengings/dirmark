# fish completion for dirmark: subcommands and bookmark names, first argument only.
# `dirmark complete-names` prints `name<TAB>hint` lines, which fish reads natively.
complete -c dirmark -f
complete -c dirmark -s h -l help -d 'Print help'
complete -c dirmark -s V -l version -d 'Print version'
complete -c dirmark -n __fish_is_first_arg -a edit -d 'Open the config file in your editor'
complete -c dirmark -n __fish_is_first_arg -a list -d 'List all bookmarks without launching the TUI'
complete -c dirmark -n __fish_is_first_arg -a '(command dirmark complete-names 2>/dev/null)'
