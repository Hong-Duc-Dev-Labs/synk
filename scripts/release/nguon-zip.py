"""Zip mã nguồn cho bộ phát hành: python -I scripts/release/nguon-zip.py <đường dẫn zip>

Bỏ thư mục sinh lại được và tài liệu nội bộ: .git, target, node_modules, dist,
release, BAN-GIAO, 1-BAN-CHAY, 2-MA-NGUON (thư mục bàn giao cũ), TIEP-TUC.md, DOC-TRUOC.txt.
"""
import os
import sys
import zipfile

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..'))
BO = {'.git', 'target', 'target-thu', 'node_modules', 'dist', 'release', 'BAN-GIAO', '1-BAN-CHAY', '2-MA-NGUON', '.vite'}
# '.git' is a file, not a folder, inside a linked worktree (it holds a local path)
BO_FILE = {'TIEP-TUC.md', 'DOC-TRUOC.txt', '.env', '.git'}


def skip_path(rel: str) -> bool:
    parts = rel.replace('\\', '/').split('/')
    return any(p in BO for p in parts) or any(p.startswith('claude_') for p in parts)


def main():
    sys.stdout.reconfigure(encoding='utf-8')
    out = sys.argv[1]
    n = 0
    with zipfile.ZipFile(out, 'w', zipfile.ZIP_DEFLATED, compresslevel=6) as z:
        for d, dirs, files in os.walk(ROOT):
            rel = os.path.relpath(d, ROOT)
            if rel != '.' and skip_path(rel):
                dirs[:] = []
                continue
            dirs[:] = [x for x in dirs if not skip_path(os.path.join(rel, x) if rel != '.' else x)]
            for f in files:
                if f in BO_FILE or f.lower().endswith(('.exe', '.pdb')):
                    continue
                p = os.path.join(d, f)
                z.write(p, os.path.relpath(p, ROOT).replace('\\', '/'))
                n += 1
    print(f'{n} file -> {out}')


if __name__ == '__main__':
    main()
