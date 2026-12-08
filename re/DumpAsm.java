// Vuelca el ensamblador de la función que contiene la dirección arg 0 al archivo arg 1.
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.*;
import java.io.*;

public class DumpAsm extends GhidraScript {
    @Override
    public void run() throws Exception {
        String[] a = getScriptArgs();
        Function f = getFunctionContaining(toAddr(a[0]));
        try (PrintWriter w = new PrintWriter(new FileWriter(a[1]))) {
            for (Instruction i : currentProgram.getListing().getInstructions(f.getBody(), true))
                w.println(i.getAddress() + "  " + i);
        }
    }
}
