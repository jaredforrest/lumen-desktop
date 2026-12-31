def artifact [path: string] {
    $env.PWD | path join artifacts $path
}

def build [attribute: string, output: string] {
    ^nix build $'.#($attribute)' --out-link $'artifacts/($output)' --option abort-on-warn true
}
