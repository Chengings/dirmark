# fish completion for dmf: bookmark names only (dmf edit/list make no sense).
complete -c dmf -f
complete -c dmf -n __fish_is_first_arg -a '(command dirmark complete-names 2>/dev/null)'
