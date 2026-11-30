from pathlib import Path
import re
import sys

root = Path(sys.argv[1])
targets = {
    'crates/cockpit-core/src/modules/oauth.rs': ('CLIENT_ID', 'CLIENT_SECRET'),
    'src-tauri/src/modules/oauth.rs': ('CLIENT_ID', 'CLIENT_SECRET'),
    'src-tauri/src/modules/t3code_provider_bindings.rs': (
        'ANTIGRAVITY_OAUTH_CLIENT_ID', 'ANTIGRAVITY_OAUTH_CLIENT_SECRET'),
}
for name, constants in targets.items():
    path = root / name
    content = path.read_text()
    for constant in constants:
        pattern = r'(\bconst\s+' + constant + r'\s*:\s*&str\s*=\s*)"(?:\\.|[^"\\])*";'
        content, count = re.subn(pattern, lambda match: match.group(1) + '"";', content)
        if count != 1:
            raise SystemExit('Unexpected inherited OAuth constant structure: ' + name + '/' + constant)
    path.write_text(content)
print('Removed the six inherited Google OAuth constant values before staging source.')
