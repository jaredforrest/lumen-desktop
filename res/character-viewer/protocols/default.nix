# Keep the upstream event and request order. The scanner must receive the
# original document, including the copyright notice and descriptions.
let
  document = builtins.concatStringsSep "\n" (map builtins.readFile [
    ./input-method-v2/protocol.xml
    ./input-method-v2/events.xml
    ./input-method-v2/requests.xml
    ./input-method-v2/interfaces.xml
  ]);
in
assert builtins.hashString "sha256" document == "99414dbad9458e71aa1fa01bc45f94ca6685787bfcb4d98948f72c1b45b60703";
builtins.toFile "input-method-unstable-v2.xml" document
