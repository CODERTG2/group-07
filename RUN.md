# Running eta

## Successfully tested on 
- Windows 11
- Rust 1.98
- llama.cpp build 10499 
- Qwen3.6-35B-A3B IQ3_S

## Dependencies
- **Rust**
- **llama.cpp's `llama-server`**
- **Any GGUF chat model that supports tool calling.** Only Qwen3.6-35B-A3B IQ3_S was tested, but any model supporting tool calls *should* work


## Running Instructions
Start the model server:
```powershell
& "C:\PATH\TO\llama-server.exe" -m "C:\PATH\TO\MODEL.gguf" --jinja -c 32768 --port 8080 --presence-penalty 1.5 --min-p 0 
```

Move into the `eta-harness` directory, then run: 
```powershell
cargo run -p eta
```    

Note that eta's workspace is only the directory you run it in, so use `-C` to set eta's workspace to a different directory:
```powershell
cargo run -p eta -- -C C:\PATH\TO\DIRECTORY
```
