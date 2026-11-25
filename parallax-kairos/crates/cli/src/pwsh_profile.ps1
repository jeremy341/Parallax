# Parallax reads which folder a shell is in from Windows, and PowerShell only tells Windows the folder it started in.
# Before every prompt this copies the folder you cd'd to over. parallax uninstall takes these lines out again.
if ("$function:prompt" -notmatch 'ParallaxPrompt') {
    $global:ParallaxPrompt = $function:prompt
    function global:prompt {
        $out = & $global:ParallaxPrompt
        try { [Environment]::CurrentDirectory = $ExecutionContext.SessionState.Path.CurrentFileSystemLocation.ProviderPath } catch {}
        $out
    }
}
