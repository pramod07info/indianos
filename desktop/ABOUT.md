# About IndianOS

Open **Settings → About IndianOS** from Home Canvas, or search **About IndianOS** or **System Info** in the Command Palette. This is a native, read-only panel rendered by the existing Ring 3 compositor.

- **Overview** identifies Home Canvas and shows the actual current framebuffer dimensions, including on the compact desktop. It does not query host or hardware identity or guess a build number.
- **Release Scope** explains that the target is a QEMU desktop alpha, real laptops are not qualified, Files is read-only, and developer workstations and server are outside this alpha. These are product-scope notes, not a test result or emulator detection.
- **Desktop Help** links to the existing Guided Help, Accessibility, and Display pages. It does not change any settings. The linked pages keep their ordinary Settings navigation.
- Use **Tab** and **Enter** or click an action. **Back to About** and **Back to Settings** restore focus to the action that opened the page. The ordinary Apps toggle closes Settings and returns to the current app.

The panel has no new service, filesystem or network access, kernel calls, or persistent preferences.
