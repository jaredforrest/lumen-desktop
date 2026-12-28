use super::*;
impl Fixture {
    pub(super) fn run(&mut self) -> Result<()> {
        self.initialize()?; // Register the wire event subscription before exercising focus and checked states.
        let registry = Proxy::new(
            self.a11y()?,
            "org.a11y.atspi.Registry",
            "/org/a11y/atspi/registry",
            "org.a11y.atspi.Registry",
        )?;
        let _: () = registry.call(
            "RegisterEvent",
            &("object:state-changed", Vec::<String>::new()),
        )?;
        let event_bus = self.a11y()?.clone();
        self.observe(&event_bus)?;
        self.check_focus()?;
        self.check_widgets()?;
        self.check_groups()?;
        self.check_session()?;
        self.run_actions()?;
        self.run_results()?;
        self.run_dock()?;
        if self.o.full_shell {
            self.run_full_shell()?;
        }
        self.finish()
    }
}
impl Fixture {
    fn initialize(&mut self) -> Result<()> {
        self.setup()?;
        self.start_a11y()?;
        self.start_sway()?;
        self.shell()?;
        self.keys(&["-k", "Tab"])?;
        Ok(())
    }
}
