use lumen_file_jobs::archive::extract;
use std::fs;
use std::path::PathBuf;
struct Fixture(PathBuf);
impl Fixture {
    fn new()->Self {let p=std::env::temp_dir().join(format!("lumen-zip-{}",
                fs::read_to_string("/proc/sys/kernel/random/uuid").unwrap().trim()));fs::create_dir(&p).unwrap();
        Self(p)}
    fn zip(&self,bytes:&[u8])->PathBuf {let p=self.0.join("download.zip");fs::write(&p,bytes).unwrap();p}
    fn clean(&self){assert_eq!(fs::read_dir(&self.0).unwrap().count(),1);}
}
impl Drop for Fixture {fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
#[test]
fn extracts_nested_files_without_modifying_archive_and_keeps_existing_folder(){
    let f=Fixture::new();let bytes=include_bytes!("fixtures/valid.zip");let zip=f.zip(bytes);
    fs::create_dir(f.0.join("download")).unwrap();fs::write(f.0.join("download/keep.txt"),"existing").unwrap();
    let mut count=0;let target=extract(&zip,|_,size|{count+=size;Ok(())}).unwrap();
    assert_eq!(target,f.0.join("download 2"));
    assert_eq!(fs::read_to_string(target.join("Documents/hello.txt")).unwrap(),"Hello from a ZIP\n");
    assert_eq!(fs::read_to_string(f.0.join("download/keep.txt")).unwrap(),"existing");
    assert_eq!(fs::read(zip).unwrap(),bytes);assert!(count>0);
}
#[test]
fn cancellation_removes_partial_output_and_preserves_zip(){
    let f=Fixture::new();let bytes=include_bytes!("fixtures/valid.zip");let zip=f.zip(bytes);
    assert!(extract(&zip,|_,size|if size>0 {Err("Cancelled; source was kept".into())}
            else{Ok(())}).unwrap_err().starts_with("Cancelled;"));
    f.clean();assert_eq!(fs::read(zip).unwrap(),bytes);
}
#[test]
fn unsafe_entries_and_corrupt_data_leave_no_extracted_files(){
    for bytes in [include_bytes!("fixtures/traversal.zip").as_slice(),
        include_bytes!("fixtures/absolute.zip").as_slice(),include_bytes!("fixtures/backslash.zip").as_slice(),
        include_bytes!("fixtures/symlink.zip").as_slice(),include_bytes!("fixtures/corrupt.zip").as_slice(),
        b"not a ZIP".as_slice()] {
        let f=Fixture::new();let zip=f.zip(bytes);assert!(extract(&zip,|_,_|Ok(())).is_err());f.clean();
        assert_eq!(fs::read(zip).unwrap(),bytes);
    }
}
#[test]
fn concurrent_destination_creation_never_overwrites(){
    let f=Fixture::new();let zip=f.zip(include_bytes!("fixtures/valid.zip"));
    let target=extract(&zip,|_,_|{fs::create_dir_all(f.0.join("download")).unwrap();Ok(())}).unwrap();
    assert_eq!(target,f.0.join("download 2"));assert_eq!(fs::read_dir(f.0.join("download")).unwrap().count(),0);
}
