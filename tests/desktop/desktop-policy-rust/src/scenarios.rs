use super::*;

pub(super) struct Scenario {
    pub name: &'static str,
    pub target: &'static str,
    pub scene: &'static str,
    pub single_output: bool,
    pub run: fn(&mut Context) -> Result<()>,
}
pub(super) fn lookup(name: &str) -> Result<&'static Scenario> {
    SCENARIOS
        .iter()
        .chain(interactions::SCENARIOS)
        .find(|item| item.name == name)
        .ok_or_else(|| fail(format!("Unknown argument {name}")))
}
const SCENARIOS: &[Scenario] = &[
    Scenario {
        name: "application",
        target: "membershipAudit",
        scene: include_str!("../application.qml"),
        single_output: false,
        run: application::run,
    },
    Scenario {
        name: "lifecycle",
        target: "desktopAudit",
        scene: include_str!("../lifecycle.qml"),
        single_output: false,
        run: lifecycle::run,
    },
    Scenario {
        name: "display",
        target: "desktopAudit",
        scene: include_str!("../lifecycle.qml"),
        single_output: false,
        run: display::run,
    },
    Scenario {
        name: "display-recovery",
        target: "displaySpaceRecovery",
        scene: include_str!("../display_recovery.qml"),
        single_output: false,
        run: |ctx| display_recovery::run(ctx, ctx.opt.scenario.ends_with("legacy")),
    },
    Scenario {
        name: "display-recovery-legacy",
        target: "displaySpaceRecovery",
        scene: include_str!("../display_recovery.qml"),
        single_output: false,
        run: |ctx| display_recovery::run(ctx, ctx.opt.scenario.ends_with("legacy")),
    },
    Scenario {
        name: "owned-geometry",
        target: "ownedGeometryAudit",
        scene: include_str!("../owned_geometry.qml"),
        single_output: false,
        run: |ctx| owned_geometry::run(ctx, ctx.opt.scenario.ends_with("legacy")),
    },
    Scenario {
        name: "owned-geometry-legacy",
        target: "ownedGeometryAudit",
        scene: include_str!("../owned_geometry.qml"),
        single_output: false,
        run: |ctx| owned_geometry::run(ctx, ctx.opt.scenario.ends_with("legacy")),
    },
    Scenario {
        name: "owned-components",
        target: "ownedComponentsAudit",
        scene: include_str!("../owned_components.qml"),
        single_output: false,
        run: |ctx| owned_geometry::components(ctx, ctx.opt.scenario.ends_with("legacy")),
    },
    Scenario {
        name: "owned-components-legacy",
        target: "ownedComponentsAudit",
        scene: include_str!("../owned_components.qml"),
        single_output: false,
        run: |ctx| owned_geometry::components(ctx, ctx.opt.scenario.ends_with("legacy")),
    },
    Scenario {
        name: "owned-inactive",
        target: "desktopAudit",
        scene: include_str!("../owned_inactive.qml"),
        single_output: false,
        run: |ctx| owned_inactive::run(ctx, ctx.opt.scenario.ends_with("native")),
    },
    Scenario {
        name: "owned-inactive-native",
        target: "desktopAudit",
        scene: include_str!("../owned_inactive.qml"),
        single_output: false,
        run: |ctx| owned_inactive::run(ctx, ctx.opt.scenario.ends_with("native")),
    },
    Scenario {
        name: "typography",
        target: "ownedText",
        scene: include_str!("../typography.qml"),
        single_output: false,
        run: typography::run,
    },
    Scenario {
        name: "desktop-typography",
        target: "desktopText",
        scene: include_str!("../desktop_typography.qml"),
        single_output: true,
        run: desktop_typography::run,
    },
    Scenario {
        name: "utility-typography",
        target: "utilityTypography",
        scene: include_str!("../utility_typography.qml"),
        single_output: true,
        run: utility_typography::run,
    },
    Scenario {
        name: "calendar-detail-typography",
        target: "calendarDetails",
        scene: include_str!("../calendar_detail_typography.qml"),
        single_output: true,
        run: calendar_detail_typography::run,
    },
    Scenario {
        name: "overview-typography",
        target: "overviewText",
        scene: include_str!("../overview_typography.qml"),
        single_output: true,
        run: overview_typography::run,
    },
];
mod interactions;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unique_scenarios() {
        let names = SCENARIOS
            .iter()
            .chain(interactions::SCENARIOS)
            .map(|s| s.name)
            .collect::<BTreeSet<_>>();
        assert_eq!(names.len(), 31);
        assert_eq!(names.len(), SCENARIOS.len() + interactions::SCENARIOS.len());
        assert!(lookup("display-recovery-unknown").is_err());
    }
    #[test]
    fn recovery_uses_dedicated_scene() {
        for name in ["display-recovery", "display-recovery-legacy"] {
            let item = lookup(name).unwrap();
            assert_eq!(item.target, "displaySpaceRecovery");
            assert_eq!(item.scene, include_str!("../display_recovery.qml"));
            assert!(!item.single_output);
        }
    }
}
