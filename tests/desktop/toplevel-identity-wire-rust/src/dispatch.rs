use super::*;

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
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
impl Dispatch<foreign::ZwlrForeignToplevelManagerV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &foreign::ZwlrForeignToplevelManagerV1,
        event: foreign::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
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
impl Dispatch<handle::ZwlrForeignToplevelHandleV1, ()> for State {
    fn event(
        state: &mut Self,
        proxy: &handle::ZwlrForeignToplevelHandleV1,
        event: handle::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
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
impl Dispatch<bridge::LumenToplevelIdentityManagerV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &bridge::LumenToplevelIdentityManagerV1,
        _: bridge::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<reply::LumenToplevelIdentityReplyV1, Request> for State {
    fn event(
        state: &mut Self,
        _: &reply::LumenToplevelIdentityReplyV1,
        event: reply::Event,
        request: &Request,
        _: &Connection,
        _: &QueueHandle<Self>,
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
