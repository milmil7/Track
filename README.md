# 🚄 Track Programming Language

**Track** is a blazing-fast, terminal-based scripting language inspired by train tracks — where every command flows straight and smooth.

## ✨ Features

- Minimal syntax and powerful extensibility
- Interactive Track Shell with beautiful ANSI UI
- Command plugin system (drop `.track` files into `COMMANDS/` and go!)
- Zero install needed for plugins — works out of the box
- Written in Rust for speed and safety

## 📦 Getting Started

```bash
# Clone the repo
$ git clone https://github.com/milmil7/Track.git
$ cd Track

# Build the language
$ cargo build --release

# Run the Track Shell
$ ./target/release/track
```

## 🧩 Command Plugin System

Track supports a zero-config plugin system:

- All command definitions go in the `COMMANDS/` folder.
- Each `.track` file defines a single command.
- The Track Shell loads them automatically on startup.

Want to add your own command? Just drop your `.track` file in `COMMANDS/`. Done.

## 🧪 Example Command File

```track
COMMAND greet {
    print("Hello from Track!");
}
```

## 📝 Documentation

🚧 The official documentation is **currently under construction**. Stay tuned!

In the meantime, explore the sample commands in the `COMMANDS/` folder or dig through the source code.

## 🤝 Contributing

Pull requests are always welcome! Whether it’s a new feature, command, or bug fix — your help means a lot.

1. Fork it 💻
2. Create your feature branch (`git checkout -b my-new-feature`)
3. Commit your changes (`git commit -am 'Add something'`)
4. Push to the branch (`git push origin my-new-feature`)
5. Create a new Pull Request 🚀

---

\*\*Made with ❤️ in Rust by \*\*[**@milmil7**](https://github.com/milmil7)

:)
