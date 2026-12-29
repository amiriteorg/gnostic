// R01 as two preCICE participants, one per process. Physics from docket 03 section 13B, written here on its own
// and sharing no code with the Rust arms.
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <precice/precice.hpp>
#include <string>
#include <vector>

int main(int argc, char **argv) {
  if (argc != 5) return 2;  // Drive|Mass  current|voltage  active|frozen  substeps
  const std::string who = argv[1];
  const bool drive = who == "Drive", current = !std::strcmp(argv[2], "current"), frozen = !std::strcmp(argv[3], "frozen");
  const int sub = std::atoi(argv[4]);
  auto power = [&](double T) {
    const double R = 10.0 * (1.0 + 0.004 * ((frozen ? 300.0 : T) - 300.0));
    return current ? 1.0 * 1.0 * R : 10.0 * 10.0 / R;
  };
  precice::Participant p(who, "precice-config.xml", 0, 1);
  const std::string mesh = who + "-Mesh", in = drive ? "Temperature" : "Power", out = drive ? "Power" : "Temperature";
  std::vector<double> at{0.0, 0.0}, x(1), y(1);
  std::vector<precice::VertexID> id(1);
  p.setMeshVertices(mesh, at, id);
  double T = 300.0, t = 0.0, saved_T = T, saved_t = t, work = 0.0, saved_work = 0.0;
  if (p.requiresInitialData()) {
    y[0] = drive ? power(300.0) : 300.0;
    p.writeData(mesh, out, id, y);
  }
  p.initialize();
  auto read = [&](double ahead) { p.readData(mesh, in, id, ahead, x); return x[0]; };
  long reads = 0, writes = 0, bad = 0;
  if (!drive) std::printf("0 300\n");
  while (p.isCouplingOngoing()) {
    if (p.requiresWritingCheckpoint()) { saved_T = T; saved_t = t; saved_work = work; ++writes; }
    const double window = p.getMaxTimeStepSize(), h = window / sub;
    for (int k = 0; k < sub; ++k) {
      const double step = k + 1 == sub ? p.getMaxTimeStepSize() : h;
      if (drive) {
        const double a = power(read(0)), b = power(read(step / 2)), c = power(read(step));
        work += step / 6 * (a + 4 * b + c);
        y[0] = c;
      } else {
        auto f = [&](double P, double T) { return (P - 0.5 * (T - 300.0)) / 2.0; };
        const double P0 = read(0), P1 = read(step / 2), P2 = read(step);
        const double a = f(P0, T), b = f(P1, T + step / 2 * a), c = f(P1, T + step / 2 * b), d = f(P2, T + step * c);
        T += step / 6 * (a + 2 * b + 2 * c + d);
        y[0] = T;
      }
      t += step;
      p.writeData(mesh, out, id, y);
      p.advance(step);
    }
    if (p.requiresReadingCheckpoint()) {
      T = saved_T; t = saved_t; work = saved_work; ++reads;
      if (T != saved_T) ++bad;
    } else if (!drive) {
      std::printf("%.10g %.12f\n", t, T);
    }
  }
  if (drive) std::printf("work %.9f\n", work);
  std::printf("# checkpoints written %ld, restored %ld\n", writes, reads);
  p.finalize();
}
