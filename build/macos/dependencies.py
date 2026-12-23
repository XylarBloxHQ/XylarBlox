import re
import shutil
import struct
import subprocess
from pathlib import Path

SYSTEM_PREFIXES = (
    "/usr/lib/",
    "/System/Library/",
    "/System/iOSSupport/",
    "/Library/Apple/",
)
MACHO_ARCHITECTURES = {
    0x00000007: "i386",
    0x0000000C: "arm",
    0x01000007: "x86_64",
    0x0100000C: "arm64",
}


def _uses_native_tools():
    return shutil.which("otool") is not None and shutil.which("install_name_tool") is not None


def dependencies(binary):
    if _uses_native_tools():
        output = subprocess.check_output(["otool", "-L", str(binary)], text=True)
        lines = output.splitlines()[1:]
        return [line.split(" (compatibility version")[0].strip() for line in lines if line.strip()]
    output = subprocess.check_output(
        ["llvm-objdump", "--macho", "--dylibs-used", str(binary)], text=True
    )
    return re.findall(r"^\s+(\S+) \(compatibility version", output, re.MULTILINE)


def install_name(binary):
    if _uses_native_tools():
        output = subprocess.check_output(["otool", "-D", str(binary)], text=True)
        lines = output.splitlines()
        return lines[1].strip() if len(lines) > 1 else None
    output = subprocess.check_output(
        ["llvm-objdump", "--macho", "--all-headers", str(binary)], text=True
    )
    match = re.search(
        r"cmd LC_ID_DYLIB\s*\n\s*cmdsize \d+\s*\n\s*name (\S+) \(offset", output
    )
    return match.group(1) if match else None


def architectures(binary):
    header = Path(binary).read_bytes()[:4096]
    if len(header) < 8:
        raise RuntimeError(f"{binary} is too short to be a Mach-O file")
    magic = struct.unpack(">I", header[:4])[0]
    if magic in (0xCAFEBABE, 0xCAFEBABF):
        entry_size = 20 if magic == 0xCAFEBABE else 32
        count = struct.unpack(">I", header[4:8])[0]
        names = set()
        for index in range(count):
            start = 8 + index * entry_size
            cpu = struct.unpack(">I", header[start : start + 4])[0]
            names.add(MACHO_ARCHITECTURES.get(cpu, hex(cpu)))
        return names
    if magic == 0xFEEDFACF:
        cpu = struct.unpack(">I", header[4:8])[0]
        return {MACHO_ARCHITECTURES.get(cpu, hex(cpu))}
    if magic in (0xCEFAEDFE, 0xCFFAEDFE):
        cpu = struct.unpack("<I", header[4:8])[0]
        return {MACHO_ARCHITECTURES.get(cpu, hex(cpu))}
    raise RuntimeError(f"{binary} is not a Mach-O file")


def minimum_macos(binary):
    if _uses_native_tools():
        output = subprocess.check_output(["vtool", "-show-build", str(binary)], text=True)
        match = re.search(r"^\s*minos\s+(\S+)", output, re.MULTILINE)
        return match.group(1) if match else None
    output = subprocess.check_output(
        ["llvm-objdump", "--macho", "--private-headers", str(binary)], text=True
    )
    match = re.search(r"LC_BUILD_VERSION\s*\n.*?^\s*minos\s+(\S+)", output, re.MULTILINE | re.DOTALL)
    if match:
        return match.group(1)
    match = re.search(r"LC_VERSION_MIN_MACOSX\s*\n.*?^\s*version\s+(\S+)", output, re.MULTILINE | re.DOTALL)
    return match.group(1) if match else None


def version_tuple(version):
    return tuple(int(part) for part in version.split("."))


def is_system(dependency):
    return dependency.startswith(SYSTEM_PREFIXES)


def _rewrite(binary, changes, new_id):
    arguments = []
    if new_id:
        arguments.extend(["-id", new_id])
    for old, new in changes:
        if old != new:
            arguments.extend(["-change", old, new])
    if not arguments:
        return
    tool = "install_name_tool" if _uses_native_tools() else "llvm-install-name-tool"
    subprocess.run([tool, *arguments, str(binary)], check=True)


def _formula_of(dependency):
    parts = Path(dependency).parts
    for anchor in ("opt", "Cellar"):
        if anchor in parts:
            index = parts.index(anchor)
            if index + 1 < len(parts):
                return parts[index + 1]
    return None


def _library_pool(cellar):
    pool = {}
    for library in cellar.glob("*/*/lib/*.dylib"):
        if library.is_file():
            pool.setdefault(library.name, []).append(library.resolve())
    return pool


def _pick(pool, dependency, architecture):
    name = Path(dependency).name
    candidates = [path for path in pool.get(name, []) if architecture in architectures(path)]
    if not candidates:
        return None
    formula = _formula_of(dependency)
    matching = [path for path in candidates if formula and path.parents[2].name == formula]
    choices = matching or candidates
    return sorted(choices)[-1]


def bundle(executable, contents, cellar):
    frameworks = contents / "Frameworks"
    frameworks.mkdir()
    architecture = architectures(executable)
    if len(architecture) != 1:
        raise RuntimeError(f"{executable} is not a single-architecture binary: {architecture}")
    architecture = architecture.pop()
    pool = _library_pool(cellar)
    queue = [executable]
    copied = {}
    sources = {}
    while queue:
        binary = queue.pop()
        binary_architectures = architectures(binary)
        if binary_architectures != {architecture}:
            raise RuntimeError(
                f"{binary} is {binary_architectures}, expected only {architecture}"
            )
        changes = []
        for dependency in dependencies(binary):
            if is_system(dependency):
                continue
            name = Path(dependency).name
            destination = frameworks / name
            if name not in copied:
                source = _pick(pool, dependency, architecture)
                if source is None:
                    raise RuntimeError(
                        f"Missing {architecture} dependency {dependency} for {binary}"
                    )
                shutil.copy(source, destination)
                destination.chmod(0o755)
                copied[name] = destination
                sources[name] = source
                queue.append(destination)
            replacement = (
                "@loader_path/" + name
                if binary.parent == frameworks
                else "@executable_path/../Frameworks/" + name
            )
            changes.append((dependency, replacement))
        new_id = "@loader_path/" + binary.name if binary.parent == frameworks else None
        _rewrite(binary, changes, new_id)
    verify(executable, contents, architecture)
    write_licenses(contents, cellar, sources)
    print(f"Bundled and verified {len(copied)} {architecture} libraries")


def write_licenses(contents, cellar, sources):
    licenses = contents / "Resources/licenses"
    formulas = {}
    for source in sources.values():
        package = source.parents[2]
        formulas[package.name] = package
    for name, package in formulas.items():
        for license_file in package.glob("*/**/LICENSE*"):
            if license_file.is_file():
                destination = licenses / name / license_file.name
                destination.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy(license_file, destination)
    notices = contents / "Resources/THIRD_PARTY_NOTICES.txt"
    lines = ["Bundled libraries:", ""]
    for name in sorted(sources):
        package = sources[name].parents[2]
        lines.append(f"{name}  {package.name} {sources[name].parents[1].name}")
    notices.write_text("\n".join(lines) + "\n")


def verify(executable, contents, architecture):
    frameworks = contents / "Frameworks"
    binaries = [executable, *sorted(frameworks.glob("*.dylib"))]
    problems = []
    for binary in binaries:
        found = architectures(binary)
        if found != {architecture}:
            problems.append(f"{binary.name}: architecture {sorted(found)}")
        if binary.parent == frameworks:
            expected_id = "@loader_path/" + binary.name
            actual_id = install_name(binary)
            if actual_id != expected_id:
                problems.append(f"{binary.name}: install name {actual_id!r}")
        for dependency in dependencies(binary):
            if is_system(dependency):
                continue
            if binary.parent == frameworks:
                if not dependency.startswith("@loader_path/"):
                    problems.append(f"{binary.name}: absolute dependency {dependency}")
                    continue
                target = frameworks / Path(dependency).name
            else:
                if not dependency.startswith("@executable_path/../Frameworks/"):
                    problems.append(f"{binary.name}: absolute dependency {dependency}")
                    continue
                target = frameworks / Path(dependency).name
            if not target.is_file():
                problems.append(f"{binary.name}: missing dependency {dependency}")
            elif architectures(target) != {architecture}:
                problems.append(f"{binary.name}: mixed-architecture dependency {dependency}")
    if problems:
        raise RuntimeError("Bundle verification failed:\n" + "\n".join(problems))
    return binaries
