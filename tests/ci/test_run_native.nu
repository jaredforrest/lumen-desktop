def require [condition: bool, message: string] {
    if not $condition { error make {msg: $message} }
}

source native-inventory.nu

def verify-cases [runner: path, workspace: path] {
    for case in [
        {name: success, source: 'print "Synthetic success"', code: 0, expected: 'Synthetic success'}
        {name: failure, source: 'exit 7', code: 7, expected: ''}
        {name: warning, source: 'print "ResourceWarning: leaked"', code: 1, expected: 'ResourceWarning:'}
        {
            name: unraisable
            source: 'print --stderr "Exception ignored while finalizing synthetic fixture"'
            code: 1
            expected: 'Exception ignored while finalizing'
        }
    ] {
        let folder = ($workspace | path join $case.name)
        mkdir $folder
        cd $folder
        let result = (^nu $runner synthetic -- nu -c $case.source | complete)
        require ($result.exit_code == $case.code) $'Wrong native guard exit for ($case.name): ($result.exit_code)'
        let logs = (glob 'artifacts/native-command-logs/*.log')
        require (($logs | length) == 1) $'Wrong log count for ($case.name)'
        let log = (open --raw ($logs | first))
        require ($log | str contains $case.expected) $'Missing retained output for ($case.name)'
    }
}

def main [] {
    let root = ($env.FILE_PWD | path dirname | path dirname)
    let runner = ($root | path join tests ci run-native.nu)
    verify-inventory $root
    let workspace = (^mktemp -d | str trim)
    verify-cases $runner $workspace
    let inherited = ($workspace | path join ('long-inherited-temp-parent-' | fill --width 100 --character x))
    mkdir $inherited
    let folder = ($workspace | path join short-temp-policy)
    mkdir $folder
    cd $folder
    with-env {TMPDIR: $inherited} {
        let result = (^nu $runner short-temp -- nu -c 'print $env.TMPDIR' | complete)
        require ($result.exit_code == 0) 'Short native temp policy failed'
        require (($result.stdout | str trim) == '/tmp') 'Native child inherited an overlong temporary parent'
        require ($env.TMPDIR == $inherited) 'Native guard changed its caller temporary parent'
        let log = (glob 'artifacts/native-command-logs/*.log' | first | open --raw)
        require (($log | str trim) == '/tmp') 'Short native temp policy output was not retained'
    }
    cd $root
    rm --recursive $workspace
    print 'PASS native diagnostic guard and workflow coverage'
}
