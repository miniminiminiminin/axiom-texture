# axiom-texture

**글 몇 줄로 PBR 텍스처를 기릅니다.** 스캔도 사진도 학습 모델도 쓰지 않습니다. 재질은 한 줄이 유전자 하나인 글 파일이고, 그래픽카드가 표면의 모든 칸에서
그 줄들을 차례로 실행합니다. 결, 모공, 고랑, 갈라진 금은 칸들이 이웃을 보며 스스로 자리를 잡는 세포 자동자가 만듭니다. 색, 높이, 노멀, 거칠기, 금속성이 한 과정에서
함께 나오므로 때는 낮은 곳에 고이고 닳음은 높은 곳에 생깁니다.

![재질 열여섯 가지](docs/materials.jpg)

## 쓰는 법

Windows 10/11, 셰이더 모델 6.6을 아는 Direct3D 12 그래픽카드, [Rust](https://rustup.rs) 1.87 이상, Windows SDK 10.0.22621 이상이 필요합니다.

```
cargo run --release -- leather "rust dust=0.4" --out out     # 이름 뒤 NAME=수 는 유전자의 세기
cargo run --release -- mud --size 300 --texel 0.15 --seed 7  # 크기와 칸은 mm
cargo run --release -- --list                                # 들어 있는 재질
cargo run --release -- plate --genes mine                    # 내가 쓴 mine/plate.gene
```

미리보기 `leather.png`와 맵(`-colour` `-normal` `-height` `-roughness` `-metal` `-open` 등)이 나옵니다. 높이의 실제 mm는 옆의 `.json`에 있습니다.
언어 전체는 [docs/language.md](docs/language.md)(영문), 예제는 [genes](genes)에 있습니다.

## 하지 않는 것

- 이어 붙는(타일링) 텍스처는 만들지 않습니다. 필요한 크기로 기르거나(최대 4096×4096) `seed`를 바꿉니다.
- 평평한 면에만 기릅니다. 표면에 서는 것(`bears`)과 제 몸(`form`)은 읽기만 합니다.
- 기르기는 Windows에서만 됩니다.

## 라이선스

코드와 유전자 모두 [MIT](LICENSE-MIT) 또는 [Apache-2.0](LICENSE-APACHE) 가운데 골라 씁니다. 기른 텍스처는 기른 사람의 것입니다.
