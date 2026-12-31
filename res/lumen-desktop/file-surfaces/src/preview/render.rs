use super::{
    Facts, Metadata, MetadataExt, Path, PreviewSession, Unavailable, Value, file_uri,
    fs, json, local_uri, unavailable,
};
struct Source<'a> {
    path: &'a Path,
    page: u64,
    info: Metadata,
    facts: Facts,
    observed: String,
    source_identity: Value,
    capability: &'a str,
}
impl PreviewSession {
    pub fn request(
        &self,
        path: &Path,
        page: u64,
        expected: &Value,
        selected_token: Option<&str>,
        request_id: Option<u64>,
    ) -> Result<Value, Unavailable> {
        if !path.is_absolute() || page == 0 || page > 100_000 {
            return Err(unavailable(
                "invalid_request",
                "A local absolute preview path and valid page are required",
            ));
        }
        let info = fs::symlink_metadata(path)
            .map_err(|_| unavailable("source_changed", "The selected preview changed"))?;
        let source_identity = self.tag_identity(&info, expected)?;
        let observed = self.identity(path, &info)?;
        if selected_token.is_some_and(|token| token != observed) {
            return Err(unavailable(
                "source_changed",
                "The selected preview changed",
            ));
        }
        let facts = Facts::read(path)?;
        let capability = self.actions.capture(path, Some(facts), None)?;
        if info.is_file() && info.len() > 64 * 1024 * 1024 {
            return Ok(
                json!({"reason":"policy_limit","error":"This preview supports files up to 64 MiB",
                        "actionCapability":capability}),
            );
        }
        let source = Source {
            path,
            page,
            info,
            facts,
            observed,
            source_identity,
            capability: &capability,
        };
        let result = if source.info.is_file() {
            self.render_file(source, request_id)
        } else if source.info.is_dir() {
            self.render_folder(source)
        } else {
            Err(unavailable(
                "unsupported",
                "This file type cannot be previewed safely",
            ))
        };
        if result.is_err() {
            self.actions.retire(&[capability]);
        }
        result
    }
    fn render_folder(&self, source: Source) -> Result<Value, Unavailable> {
        let Source {
            path,
            page,
            facts,
            observed,
            source_identity,
            capability,
            ..
        } = source;
        let mut result = self.shared_preview(path, page)?;
        if Facts::read(path)? != facts {
            return Err(unavailable(
                "source_changed",
                "The selected preview changed",
            ));
        }
        result["actionCapability"] = json!(capability);
        result["sourceToken"] = json!(observed);
        result["sourceIdentity"] = source_identity;
        result["requestedPage"] = json!(page);
        Ok(result)
    }
    fn retain_rendered(
        &self,
        result: &mut Value,
        resource: &Path,
        active: Option<&str>,
    ) -> Result<(), Unavailable> {
        if let Some(uri) = result["uri"]
            .as_str()
            .filter(|uri| *uri != file_uri(&resource))
        {
            let rendered = local_uri(uri)
                .map_err(|_| unavailable("invalid_request", "Unsupported preview resource"))?;
            let rendered_info = fs::symlink_metadata(&rendered)
                .map_err(|_| unavailable("source_changed", "The preview resource changed"))?;
            let retained = self.resources.capture(
                &rendered,
                &self.identity(&rendered, &rendered_info)?,
                active,
            )?;
            result["uri"] = json!(file_uri(&retained));
        }
        Ok(())
    }
    fn finish_render(&self, id: u64, result: &Value) -> Result<(), Unavailable> {
        let paths = result["uri"]
            .as_str()
            .map(local_uri)
            .transpose()
            .map_err(|_| unavailable("invalid_request", "Unsupported preview resource"))?
            .into_iter()
            .collect::<Vec<_>>();
        self.requests.finish(id, &paths)?;
        Ok(())
    }
    fn render_file(&self, source: Source, request_id: Option<u64>) -> Result<Value, Unavailable> {
        let Source {
            path,
            page,
            info,
            facts,
            observed,
            source_identity,
            capability,
        } = source;
        let lease = if let Some(id) = request_id {
            Some(self.requests.work(id)?)
        } else {
            None
        };
        let active = lease.as_ref().map(|(key, _)| key.as_str());
        let resource = self.resources.capture(path, &observed, active)?;
        if let Some(id) = request_id {
            self.requests.retain_source(id, &observed)?;
        }
        let mut result = self.shared_preview(&resource, page)?;
        self.retain_rendered(&mut result, &resource, active)?;
        if Facts::read(path)? != facts {
            return Err(unavailable(
                "source_changed",
                "The selected preview changed",
            ));
        }
        self.actions
            .bind_resource(&capability, resource.clone(), Some(observed.clone()))?;
        result["actionCapability"] = json!(capability);
        result["path"] = json!(path);
        result["name"] = json!(path.file_name().unwrap_or_default().to_string_lossy());
        result["title"] = result["name"].clone();
        result["size"] = json!(info.len());
        result["mtime"] = json!(info.mtime() as f64 + info.mtime_nsec() as f64 / 1e9);
        result["mime"] = json!(mime_guess::from_path(path).first_raw().unwrap_or(""));
        result["sourceFacts"] = json!({"device":info.dev().to_string(),"inode":info.ino().to_string(),"size":info.len(),
                "mode":info.mode(),"mtimeNs":info.mtime()*1_000_000_000+info.mtime_nsec(),
                "ctimeNs":info.ctime()*1_000_000_000+info.ctime_nsec()});
        result["sourceToken"] = json!(observed);
        result["sourceIdentity"] = source_identity;
        result["resourcePath"] = json!(resource);
        result["requestedPage"] = json!(page);
        if let Some(id) = request_id {
            self.finish_render(id, &result)?;
        }
        Ok(result)
    }
}
