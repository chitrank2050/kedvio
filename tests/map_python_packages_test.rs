//! Relative Python imports respect regular packages inside source containers.
#![allow(clippy::unwrap_used)]
use kedvio::commands::map::{MapOptions, build_graph};
use std::{fs, path::Path};

fn write(root: &Path, path: &str, source: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, source).unwrap();
}

fn imports(root: &Path, path: &str) -> Vec<String> {
    build_graph(&MapOptions {
        dir: root.into(),
        max_tokens: 2000,
        max_file_size: 1024 * 1024,
        json: true,
    })
    .unwrap()
    .modules
    .into_iter()
    .find(|module| module.path == path)
    .unwrap()
    .imports
}

#[test]
fn source_containers_do_not_need_package_initializers() {
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "source/lib/pkg/__init__.py", "");
    write(
        root.path(),
        "source/lib/pkg/sessions.py",
        "class Session: pass\n",
    );
    write(
        root.path(),
        "source/lib/pkg/models.py",
        "class Response: pass\n",
    );
    write(
        root.path(),
        "source/lib/pkg/api.py",
        "from . import sessions\nfrom .models import Response\n",
    );
    write(root.path(), "source/lib/pkg/nested/__init__.py", "");
    write(
        root.path(),
        "source/lib/pkg/nested/child.py",
        "from .. import sessions\n",
    );
    assert_eq!(
        imports(root.path(), "source/lib/pkg/api.py"),
        ["source/lib/pkg/models.py", "source/lib/pkg/sessions.py"]
    );
    assert_eq!(
        imports(root.path(), "source/lib/pkg/nested/child.py"),
        ["source/lib/pkg/sessions.py"]
    );
    // The source container is not implicitly added to absolute import search paths.
    write(root.path(), "app.py", "from pkg import sessions\n");
    assert!(imports(root.path(), "app.py").is_empty());
}

#[test]
fn relative_imports_cannot_cross_regular_package_boundaries() {
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "src/pkg/__init__.py", "");
    write(root.path(), "src/pkg/api.py", "from .. import outside\n");
    write(root.path(), "src/outside.py", "class Outside: pass\n");
    write(
        root.path(),
        "src/namespace/api.py",
        "from . import sibling\n",
    );
    write(
        root.path(),
        "src/namespace/sibling.py",
        "class Sibling: pass\n",
    );
    assert!(imports(root.path(), "src/pkg/api.py").is_empty());
    assert!(imports(root.path(), "src/namespace/api.py").is_empty());
    write(root.path(), "__init__.py", "");
    assert!(imports(root.path(), "src/pkg/api.py").is_empty());
    assert!(imports(root.path(), "src/namespace/api.py").is_empty());
}

#[test]
fn selected_workspace_root_can_itself_be_a_regular_package() {
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "__init__.py", "");
    write(root.path(), "sessions.py", "class Session: pass\n");
    write(
        root.path(),
        "api.py",
        "from . import sessions\nfrom .. import outside\n",
    );
    write(root.path(), "nested/__init__.py", "");
    write(root.path(), "nested/api.py", "from .. import sessions\n");
    assert_eq!(imports(root.path(), "api.py"), ["sessions.py"]);
    assert_eq!(imports(root.path(), "nested/api.py"), ["sessions.py"]);
}

#[test]
fn relative_imports_reject_ambiguous_modules_and_package_ancestors() {
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "src/pkg/__init__.py", "");
    write(root.path(), "src/pkg/models.py", "class Response: pass\n");
    write(
        root.path(),
        "src/pkg/models/__init__.py",
        "class Response: pass\n",
    );
    write(
        root.path(),
        "src/pkg/api.py",
        "from .models import Response\n",
    );
    assert!(imports(root.path(), "src/pkg/api.py").is_empty());
    write(root.path(), "src/pkg/direct.py", "from . import models\n");
    assert!(imports(root.path(), "src/pkg/direct.py").is_empty());
    write(root.path(), "src/pkg.py", "class Competing: pass\n");
    write(root.path(), "src/pkg/nested/__init__.py", "");
    write(root.path(), "src/pkg/nested/core.py", "class Core: pass\n");
    write(
        root.path(),
        "src/pkg/nested/api.py",
        "from .core import Core\n",
    );
    assert!(imports(root.path(), "src/pkg/nested/api.py").is_empty());
}
