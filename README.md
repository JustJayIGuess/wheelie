# wheelie
> Realtime responsive LED strip animations for inline skates

<img width="815" height="460" alt="file-35c85ebd9f28fef5eb6eb9ca549a23eb" src="https://github.com/user-attachments/assets/845a180a-ad8e-42c0-b40c-e3d129769562" />

`wheelie` is the firmware for my inline skating LED project, powered by an STM32F411CEU6 MCU with LSM6DSV IMU for detecting skating gestures and one day (🙏) maybe hall effect sensor for wheel rotation to prevent groundspeed drift.

## Project Structure
The project consists of three crates, `bindgen-cli`, `firmware` and `protocol`.

- `bindgen-cli` generates a python package with bindings to `protocol` to allow deserialisation of the data saved to the onboard SD card.
- `protocol` defines data structures for storing data on the SD card.
- `firmware` contains the firmware for the STM32.
