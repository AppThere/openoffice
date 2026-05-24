/**************************************************************
 *
 * Licensed to the Apache Software Foundation (ASF) under one
 * or more contributor license agreements.  See the NOTICE file
 * distributed with this work for additional information
 * regarding copyright ownership.  The ASF licenses this file
 * to you under the Apache License, Version 2.0 (the
 * "License"); you may not use this file except in compliance
 * with the License.  You may obtain a copy of the License at
 *
 *   http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing,
 * software distributed under the License is distributed on an
 * "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
 * KIND, either express or implied.  See the License for the
 * specific language governing permissions and limitations
 * under the License.
 *
 *************************************************************/



// MARKER(update_precomp.py): autogen include statement, do not remove
#include "precompiled_sw.hxx"

// INCLUDE ---------------------------------------------------------------


#include <tools/list.hxx>
#include "wrtsh.hxx"


#include "dbui.hrc"
#include "dbui.hxx"

/*---------------------------------------------------------------------
	Beschreibung:
---------------------------------------------------------------------*/

PrintMonitor::PrintMonitor( Window *pParent, PrintMonitorType eType )
:	ModelessDialog( pParent, SW_RES(DLG_PRINTMONITOR) ),
	aDocName	(this, SW_RES( FT_DOCNAME )),
	aPrinting	(this, SW_RES(
	    eType == MONITOR_TYPE_MAIL ?
	        FT_SENDING : eType == MONITOR_TYPE_SAVE ? FT_SAVING : FT_PRINTING )),
	aPrinter	(this, SW_RES( FT_PRINTER 		)),
	aPrintInfo	(this, SW_RES( FT_PRINTINFO		)),
	aCancel		(this, SW_RES( PB_CANCELPRNMON	))
{
	switch (eType)
	{
		case MONITOR_TYPE_SAVE: SetText(SW_RES(STR_SAVEMON)); break;
		case MONITOR_TYPE_MAIL: SetText(SW_RES(STR_EMAILMON)); break;
		case MONITOR_TYPE_PRINT: break;
	}
	FreeResource();
}
/*---------------------------------------------------------------------



void CreateMonitor::SetTotalCount( sal_Int32 nTotal )
{
    m_nTotalCount = nTotal;
    UpdateCountingText();
}

void CreateMonitor::SetCurrentPosition( sal_Int32 nCurrent )
{
    m_nCurrentPosition = nCurrent;
    UpdateCountingText();
}

void CreateMonitor::SetCancelHdl( const Link& rLink )
{
    m_aCancelButton.SetClickHdl( rLink );
}
