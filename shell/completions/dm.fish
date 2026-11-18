# fish completion for dm: subcommands and bookmark names, first argument only.
# Not `complete -w dirmark`: that would also offer dirmark's -h/-V, which dm
# would capture and try to cd into.
complete -c dm -f
complete -c dm -n __fish_is_first_arg -a edit -d 'Open the config file in your editor'
complete -c dm -n __fish_is_first_arg -a list -d 'List all bookmarks without launching the TUI'
complete -c dm -n __fish_is_first_arg -a '(command dirmark complete-names 2>/dev/null)'
