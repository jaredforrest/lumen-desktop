use super::*;
impl Harness {
    pub fn certificate(&self, cert: &Path, key: &Path, common: &str, san: &str) -> Result<PathBuf> {
        let tls = self.o.tool("tls").join("bin/openssl");
        let ca = self.private.join("ca.crt");
        let ca_key = self.private.join("ca.key");
        let request = self.private.join("server.csr");
        let extensions = self.private.join("server.ext");
        self.authority(&tls, &ca, &ca_key)?;
        self.quiet(
            &tls,
            &[
                "req",
                "-new",
                "-newkey",
                "rsa:2048",
                "-nodes",
                "-keyout",
                &s(key),
                "-out",
                &s(&request),
                "-subj",
                &format!("/CN={common}"),
            ],
        )?;
        fs::write(
            &extensions,
            format!(
                "subjectAltName={san}\nbasicConstraints=critical,CA:FALSE\nextendedKeyUsage=serverAuth\n"
            ),
        )?;
        self.quiet(
            tls,
            &[
                "x509",
                "-req",
                "-in",
                &s(&request),
                "-CA",
                &s(&ca),
                "-CAkey",
                &s(&ca_key),
                "-CAcreateserial",
                "-out",
                &s(cert),
                "-days",
                "1",
                "-extfile",
                &s(&extensions),
            ],
        )?;
        Ok(ca)
    }
    fn authority(&self, tls: &Path, ca: &Path, ca_key: &Path) -> Result<()> {
        self.quiet(
            &tls,
            &[
                "req",
                "-x509",
                "-newkey",
                "rsa:2048",
                "-nodes",
                "-keyout",
                &s(&ca_key),
                "-out",
                &s(&ca),
                "-days",
                "1",
                "-subj",
                "/CN=Disposable fixture CA",
                "-addext",
                "basicConstraints=critical,CA:TRUE",
            ],
        )?;
        Ok(())
    }
}
