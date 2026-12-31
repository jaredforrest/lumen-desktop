{ nixpkgs, c, unsupervised, manual, noSleepGate, units, legacy, recoveryDisabledHome, readerHome, statusDisabled,
    statusUnit, defaultHome }:
assert statusUnit.condition;
assert !(readerHome statusDisabled).systemd.user.services.lumen-session-lock-status.condition;
assert statusUnit.content.Service.Type == "dbus";
assert statusUnit.content.Service.BusName == "org.freedesktop.ScreenSaver";
assert statusUnit.content.Install.WantedBy == [ "sway-session.target" ];
assert builtins.elem "lumen-desktop-shell.service" statusUnit.content.Unit.Before;
assert (defaultHome.wayland.windowManager.sway.config.input or {}) == {};
assert defaultHome.systemd.user.services.lumen-desktop-shell.Unit.StartLimitIntervalSec == 60;
assert defaultHome.systemd.user.services.lumen-desktop-shell.Unit.StartLimitBurst == 3;
assert defaultHome.systemd.user.services.lumen-desktop-shell.Unit.OnFailure == [ "lumen-desktop-recovery.service" ];
assert units.lumen-session-guard.condition;
assert nixpkgs.lib.hasSuffix " recover" units.lumen-session-guard.content.Service.ExecStart;
assert !legacy.lumen-session-guard.condition;
assert legacy.lumen-desktop-shell.Service.Restart == "on-failure";
assert !unsupervised.services.lumen-desktop.integrations.shellRecovery.terminateOnFailure;
assert unsupervised.systemd.services ? lumen-lock-before-sleep;
assert (readerHome manual).systemd.user.services.lumen-session-guard.condition;
assert nixpkgs.lib.hasSuffix " monitor" (readerHome manual).systemd.user.services.lumen-session-guard.content.Service
    .ExecStart;
assert !(noSleepGate.systemd.services ? lumen-lock-before-sleep);
assert noSleepGate.services.lumen-desktop.integrations.shellRecovery.terminateOnFailure;
assert units.lumen-desktop-shell.Service.Restart == "always";
assert builtins.elem "sway-session.target" units.lumen-desktop-shell.Unit.PartOf;
assert units.lumen-session-guard.content.Service.WatchdogSec == 24;
assert c.systemd.services.lumen-lock-before-sleep.serviceConfig.User == "test-user";
assert builtins.elem "sleep.target" c.systemd.services.lumen-lock-before-sleep.requiredBy;
assert c.services.lumen-desktop.integrations.shellRecovery.enableFallback;
assert recoveryDisabledHome.systemd.user.services.lumen-desktop-shell.Unit.OnFailure == [];
assert recoveryDisabledHome.systemd.user.services.lumen-desktop-shell.Unit.StartLimitBurst == 3;
assert c.services.lumen-desktop.integrations.shellRecovery.fallbackPackage == null;
assert c.boot.kernel.sysctl."vm.swappiness" == 73;
true
