// CubeIDE writes the handler of every enabled NVIC line (and SysTick_Handler) into Core/Src/stm32xxxx_it.c. The
// simulator builds a project's own handler instead of that one, so main.c may define USART2_IRQHandler and still run —
// but the same main.c in a CubeIDE project fails to link ("multiple definition of `USART2_IRQHandler'"). These are the
// handlers a source defines that CubeIDE would generate too, with the HAL callback to use instead.
// The code is in Rust (rust/stm-core/src/irqdup.rs; feature 62): this file is what the JavaScript callers import.
import {isRaFamily} from './ra-config.js';
import {rustFn} from './rust-core.js';

/** The HAL callback that takes the work of a handler, for the notice. */
export const halCallbackFor=name=>rustFn('hal_callback_for',name);

/** [{name, file, line, itFile, callback}]: handlers in the project's sources that CubeIDE also writes into it.c. A
 * handler in the form the generator writes it (its CubeMX USER CODE sections) is left alone, as is an imported it.c. */
export function cubeIdeHandlerDuplicates(project){
 if(!project?.mcu||isRaFamily(project.mcu.family))return [];
 const mcu=project.mcu;
 return rustFn('irq_duplicates',{family:mcu.family,peripherals:mcu.peripherals,pins:mcu.pins,dma:mcu.dma,nvic:mcu.nvic},
  [{name:'main.c',text:project.code||''},...(project.firmware?.files||[])].map(f=>({name:f.name,text:f.text||''})));
}

export const duplicateMessage=d=>rustFn('irq_duplicate_message',d);
