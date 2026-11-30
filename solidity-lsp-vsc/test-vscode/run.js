const fs = require('fs');
const os = require('os');
const path = require('path');
const { runTests } = require('@vscode/test-electron');

const corpus = process.env.SOL_TEST_CORPUS;

function write(root, relative, text) {
  const file = path.join(root, relative);
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, text);
}

function copyFolder(from, to) {
  fs.cpSync(from, to, { recursive: true });
}

function buildWorkspace() {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'sol-vscode-'));
  write(root, 'apps/web/package.json', '{}');
  write(root, 'packages/contracts/package.json', '{"devDependencies":{"hardhat":"^2.22.0"}}');
  write(root, 'packages/contracts/hardhat.config.ts', 'export default { solidity: "0.8.24" };\n');
  write(
    root,
    'packages/contracts/contracts/Token.sol',
    '// SPDX-License-Identifier: MIT\npragma solidity ^0.8.20;\nimport {ERC20} from "@openzeppelin/contracts/token/ERC20/ERC20.sol";\ncontract Token is ERC20 {\n    constructor() ERC20("Token", "TKN") {\n        _mint(msg.sender, 1000);\n    }\n    function who() external view returns (address) {\n        return msg.sender;\n    }\n}\n',
  );
  write(
    root,
    'services/vault/foundry.toml',
    '[profile.default]\nsrc = "src"\nsolc = "0.8.24"\n',
  );
  write(
    root,
    'services/vault/src/Vault.sol',
    '// SPDX-License-Identifier: MIT\npragma solidity ^0.8.20;\nimport {Test} from "forge-std/Test.sol";\ncontract Vault {\n    uint256 public total;\n    function add(uint256 amount) external { total += amount; }\n}\n',
  );
  if (corpus) {
    copyFolder(path.join(corpus, 'openzeppelin-contracts', 'contracts'), path.join(root, 'packages/contracts/node_modules/@openzeppelin/contracts'));
    copyFolder(path.join(corpus, 'forge-std', 'src'), path.join(root, 'services/vault/lib/forge-std/src'));
  }
  return root;
}

async function main() {
  const extensionDevelopmentPath = path.resolve(__dirname, '..');
  const extensionTestsPath = path.resolve(__dirname, 'suite.js');
  const workspace = buildWorkspace();
  const userData = fs.mkdtempSync(path.join(os.tmpdir(), 'sol-vscode-user-'));
  try {
    await runTests({
      vscodeExecutablePath: process.env.VSCODE_PATH || '/usr/share/code/code',
      extensionDevelopmentPath,
      extensionTestsPath,
      launchArgs: [workspace, '--no-sandbox', '--disable-gpu', '--disable-extensions', `--user-data-dir=${userData}`],
      extensionTestsEnv: { SOL_WORKSPACE: workspace },
    });
  } finally {
    fs.rmSync(workspace, { recursive: true, force: true });
    if (!process.env.KEEP) fs.rmSync(userData, { recursive: true, force: true });
    else console.log('USERDATA', userData);
  }
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
