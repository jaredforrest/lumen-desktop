use super::*;

impl FixtureEvent<()> for wl_registry::WlRegistry {
    fn apply(
        state: &mut State,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        qh: &QueueHandle<State>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            if interface == "lumen_toplevel_identity_manager_v1" {
                state.manager = Some(registry.bind(name, version.min(1), qh, ()));
                state.request_initial(qh);
            } else if interface == "zwlr_foreign_toplevel_manager_v1" {
                registry.bind::<foreign::ZwlrForeignToplevelManagerV1, _, _>(
                    name,
                    version.min(3),
                    qh,
                    (),
                );
            }
        }
    }
}
impl FixtureEvent<()> for foreign::ZwlrForeignToplevelManagerV1 {
    fn apply(
        state: &mut State,
        _: &foreign::ZwlrForeignToplevelManagerV1,
        event: foreign::Event,
        _: &(),
        qh: &QueueHandle<State>,
    ) {
        if let foreign::Event::Toplevel { toplevel } = event {
            state.rows.push(Row {
                handle: toplevel,
                identifier: None,
                requested: false,
            });
            state.request_initial(qh);
        }
    }
    wayland_client::event_created_child!(State, foreign::ZwlrForeignToplevelManagerV1,
        [0 => (handle::ZwlrForeignToplevelHandleV1, ())]);
}
impl FixtureEvent<()> for handle::ZwlrForeignToplevelHandleV1 {
    fn apply(
        state: &mut State,
        proxy: &handle::ZwlrForeignToplevelHandleV1,
        event: handle::Event,
        _: &(),
        qh: &QueueHandle<State>,
    ) {
        if let handle::Event::Closed = event {
            let exact = state.rows.iter().any(|row| {
                row.handle == *proxy && row.identifier.as_deref() == Some(&state.target)
            });
            if exact {
                state.closed = true;
                if let Some(manager) = &state.manager {
                    // closed is not a destructor event in the wlr protocol:
                    // deliberately retain this actual inert resource.
                    manager.resolve(
                        proxy,
                        qh,
                        Request {
                            handle: proxy.clone(),
                            inert: true,
                        },
                    );
                }
            }
        }
    }
}
impl FixtureEvent<()> for bridge::LumenToplevelIdentityManagerV1 {
    fn apply(
        _: &mut State,
        _: &bridge::LumenToplevelIdentityManagerV1,
        _: bridge::Event,
        _: &(),
        _: &QueueHandle<State>,
    ) {
    }
}
impl FixtureEvent<Request> for reply::LumenToplevelIdentityReplyV1 {
    fn apply(
        state: &mut State,
        _: &reply::LumenToplevelIdentityReplyV1,
        event: reply::Event,
        request: &Request,
        _: &QueueHandle<State>,
    ) {
        let reply::Event::Result { status, identifier } = event;
        if request.inert {
            state.inert_result = Some(
                matches!(status, WEnum::Value(reply::Status::Unavailable)) && identifier.is_empty(),
            );
        } else if matches!(status, WEnum::Value(reply::Status::Available)) && !identifier.is_empty()
        {
            if let Some(row) = state
                .rows
                .iter_mut()
                .find(|row| row.handle == request.handle)
            {
                row.identifier = Some(identifier.clone());
            }
            if identifier == state.target {
                state.ready = true;
            }
        } else {
            state.error = Some("Live resource did not resolve to a valid identifier".into());
        }
    }
}
