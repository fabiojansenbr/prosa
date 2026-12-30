use std::fs::{DirEntry, File};
use std::os::windows::{
    fs::MetadataExt,
    io::{AsRawHandle, RawHandle},
};

const FILE_ATTRIBUTE_HIDDEN: u32 = 0x02;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

// A pasta .git pode ter o atributo Hidden. Mesmo nesse caso uma junção
// não pode redirecionar a procura de regras para fora da pasta autorizada.
pub(super) fn reparse_point(meta: &std::fs::Metadata) -> bool {
    meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

fn visible_attributes(attributes: u32) -> bool {
    attributes & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_REPARSE_POINT) == 0
}

pub(super) fn visible(entry: &DirEntry) -> bool {
    entry
        .metadata()
        .is_ok_and(|meta| visible_attributes(meta.file_attributes()))
}

// BY_HANDLE_FILE_INFORMATION do Win32. Cada FILETIME é um par de DWORDs.
// MetadataExt::number_of_links ainda requer Rust nightly.
#[repr(C)]
#[derive(Default)]
struct FileInformation {
    attributes: u32,
    creation_time: [u32; 2],
    last_access_time: [u32; 2],
    last_write_time: [u32; 2],
    volume_serial: u32,
    size_high: u32,
    size_low: u32,
    links: u32,
    index_high: u32,
    index_low: u32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetFileInformationByHandle(file: RawHandle, info: *mut FileInformation) -> i32;
}

pub(super) fn single_link(file: &File, path: &std::path::Path) -> bool {
    let mut info = FileInformation::default();
    // SAFETY: o arquivo mantém o handle válido durante a chamada e info é
    // uma estrutura Win32 gravável com o layout de BY_HANDLE_FILE_INFORMATION.
    let ok = unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) };
    // Regras podem ser ocultas. Elas só alimentam o filtro de exclusão.
    let rule = path.ends_with(".ignore")
        || path.ends_with(".gitignore")
        || path.ends_with(".git/info/exclude");
    ok != 0
        && info.links == 1
        && info.attributes & FILE_ATTRIBUTE_REPARSE_POINT == 0
        && (rule || info.attributes & FILE_ATTRIBUTE_HIDDEN == 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::windows::fs::OpenOptionsExt;

    #[test]
    fn win32_file_information_layout() {
        assert_eq!(std::mem::size_of::<FileInformation>(), 52);
        assert_eq!(std::mem::offset_of!(FileInformation, links), 40);
    }

    #[test]
    fn excludes_hidden_and_reparse_entries_even_for_directories() {
        const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
        for flags in [0, FILE_ATTRIBUTE_DIRECTORY] {
            assert!(visible_attributes(flags));
            assert!(!visible_attributes(flags | FILE_ATTRIBUTE_HIDDEN));
            assert!(!visible_attributes(flags | FILE_ATTRIBUTE_REPARSE_POINT));
        }
    }

    #[test]
    fn rejects_hidden_files_and_both_names_of_a_hard_link() {
        let dir = std::env::temp_dir().join(format!(
            "prosa-links-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("source.rs");
        let alias = dir.join("alias.rs");
        let hidden = dir.join("hidden.rs");
        let source = File::create(&path).unwrap();
        let secret = File::options()
            .create_new(true)
            .write(true)
            .attributes(FILE_ATTRIBUTE_HIDDEN)
            .open(&hidden)
            .unwrap();
        for item in fs::read_dir(&dir).unwrap() {
            let entry = item.unwrap();
            assert_eq!(visible(&entry), entry.path() == path);
        }
        assert!(!single_link(&secret, &hidden));
        let rule = dir.join(".gitignore");
        let ignore = File::options()
            .create_new(true)
            .write(true)
            .attributes(FILE_ATTRIBUTE_HIDDEN)
            .open(&rule)
            .unwrap();
        assert!(single_link(&ignore, &rule));
        drop(ignore);
        assert!(single_link(&source, &path));
        fs::hard_link(&path, &alias).unwrap();
        assert!(!single_link(&source, &path));
        assert!(!single_link(&File::open(&alias).unwrap(), &alias));
        drop((source, secret));
        fs::remove_dir_all(dir).unwrap();
    }
}
