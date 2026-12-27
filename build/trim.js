// Makes the Windows app smaller: leaves out dxcompiler.dll (25 MB), which only WebGPU needs. The island doesn't use WebGPU.
const fs = require('fs'), path = require('path');
exports.default = async ({ appOutDir }) => fs.rmSync(path.join(appOutDir, 'dxcompiler.dll'), { force: true });
